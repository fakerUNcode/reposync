//! RepoSync 核心 Git & GitHub CLI 编排引擎
//!
//! 设计要点：
//! 1. 所有 git / gh 子进程强制非交互模式（GIT_TERMINAL_PROMPT=0 + SSH BatchMode=yes），Windows 下使用 CREATE_NO_WINDOW 避免后台闪黑框；
//! 2. 强制 `-c core.quotepath=false` 确保中文路径无损解析；
//! 3. 任何写操作前自动打 `refs/sync-backup/<ts>` 快照点，支持一键回滚；
//! 4. 严格遵循 tech-orator 规范：禁止直推 main、禁止 --no-verify，推送必须走 pre-commit -> GitHub PR Squash & Merge -> 双分支对齐；
//! 5. 内置 Squash 伪分叉无损对齐与 Windows 占用文件 `git commit-tree` 无工作区重写策略。

use crate::cli_env::{new_gh_command, new_git_command};
use crate::guardrails::{evaluate_guardrails, install_hooks};
use crate::models::{
    ActionResult, AppConfig, BackupRef, BranchSummary, CommitEntry, DirtyFile, RepoHealth,
    RepoSnapshot, StashEntry, SyncPlanItem,
};
use chrono::Local;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

struct CmdOutput {
    ok: bool,
    stdout: String,
    stderr: String,
}

/// 统一执行 git 命令（自动补全 GUI 缺失 PATH、跨平台无弹窗、非交互、UTF-8 中文路径、Windows OpenSSL 抗断连）
fn run_git(repo_path: &Path, args: &[&str]) -> CmdOutput {
    let mut cmd = new_git_command();
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .arg("-c")
        .arg("http.version=HTTP/1.1");

    #[cfg(target_os = "windows")]
    cmd.arg("-c").arg("http.sslbackend=openssl");

    cmd.args(args).current_dir(repo_path);

    match cmd.output() {
        Ok(out) => CmdOutput {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).trim_end().to_string(),
        },
        Err(e) => CmdOutput {
            ok: false,
            stdout: String::new(),
            stderr: format!("无法启动 git 进程（可在设置页查看环境自检或手动指定 git 路径）: {e}"),
        },
    }
}

/// 检测仓库的主分支名（优先 main，其次 master）
fn detect_default_branch(repo_path: &Path) -> String {
    if run_git(repo_path, &["rev-parse", "--verify", "refs/heads/main"]).ok
        || run_git(repo_path, &["rev-parse", "--verify", "refs/remotes/origin/main"]).ok
    {
        return "main".to_string();
    }
    if run_git(repo_path, &["rev-parse", "--verify", "refs/heads/master"]).ok
        || run_git(repo_path, &["rev-parse", "--verify", "refs/remotes/origin/master"]).ok
    {
        return "master".to_string();
    }
    "main".to_string()
}

/// 精准判断本地 pre-commit 是否不含尚未合入主分支的真实改动
/// （同时兼容：祖先关系、树完全一致、或所有独有提交均已通过 Squash Merge 等价合入）
fn is_pre_commit_safely_merged(repo_path: &Path, default_branch: &str) -> bool {
    if !run_git(repo_path, &["rev-parse", "--verify", "refs/heads/pre-commit"]).ok {
        return true;
    }
    if !run_git(
        repo_path,
        &["rev-parse", "--verify", &format!("refs/heads/{default_branch}")],
    )
    .ok
    {
        return false;
    }
    // 1. pre-commit 是 main 的祖先（或同一提交）
    if run_git(repo_path, &["merge-base", "--is-ancestor", "pre-commit", default_branch]).ok {
        return true;
    }
    // 2. pre-commit 与 main 文件树完全一致（典型刚完成一次 Squash Merge）
    if run_git(repo_path, &["diff", "--quiet", default_branch, "pre-commit"]).ok {
        return true;
    }
    // 3. pre-commit 与 origin/main 文件树完全一致
    let remote_default = format!("origin/{default_branch}");
    if run_git(repo_path, &["rev-parse", "--verify", &remote_default]).ok
        && run_git(repo_path, &["diff", "--quiet", &remote_default, "pre-commit"]).ok
    {
        return true;
    }
    // 4. git cherry 检查：若 pre-commit 相对于 main 的所有提交均已补丁等价合入（无 '+' 行），则安全
    let cherry = run_git(repo_path, &["cherry", default_branch, "pre-commit"]);
    if cherry.ok {
        let has_unmerged = cherry
            .stdout
            .lines()
            .any(|line| line.trim_start().starts_with('+'));
        if !has_unmerged {
            return true;
        }
    }
    false
}

/// 统一执行 gh CLI 命令（自动解析 Homebrew/Program Files 绝对路径、注入增强 PATH、禁分页器、含瞬断重试与认证错误识别）
fn run_gh(repo_path: &Path, args: &[&str]) -> CmdOutput {
    let exec_once = || -> CmdOutput {
        let mut cmd = new_gh_command();
        cmd.args(args).current_dir(repo_path);
        match cmd.output() {
            Ok(out) => CmdOutput {
                ok: out.status.success(),
                stdout: String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
                stderr: String::from_utf8_lossy(&out.stderr).trim_end().to_string(),
            },
            Err(e) => CmdOutput {
                ok: false,
                stdout: String::new(),
                stderr: format!(
                    "无法启动 gh 进程（请确认已安装 GitHub CLI，或在“工作区与外观”设置页查看检测路径/手动指定 gh 路径）: {e}"
                ),
            },
        }
    };

    let mut res = exec_once();
    let lower_err = res.stderr.to_lowercase();
    if !res.ok
        && (lower_err.contains("eof")
            || lower_err.contains("connection reset")
            || lower_err.contains("tls handshake timeout")
            || lower_err.contains("i/o timeout"))
    {
        std::thread::sleep(std::time::Duration::from_secs(2));
        res = exec_once();
    }

    if !res.ok {
        let err_l = res.stderr.to_lowercase();
        if err_l.contains("not logged into any github hosts")
            || err_l.contains("gh auth login")
            || err_l.contains("authentication required")
        {
            res.stderr = format!(
                "gh 尚未登录 GitHub，请先在终端运行 `gh auth login` 完成认证后再重试。（原始提示: {}）",
                res.stderr
            );
        }
    }
    res
}

/// 精准查找当前 head=pre-commit 的打开中 PR（返回 (number, url)），绝不误命中已关闭/已合并的历史 PR
fn find_open_pre_commit_pr(repo_path: &Path) -> Option<(String, String)> {
    let out = run_gh(
        repo_path,
        &[
            "pr",
            "list",
            "--head",
            "pre-commit",
            "--state",
            "open",
            "--json",
            "number,url",
            "--limit",
            "1",
            "-q",
            ".[0] | \"\\(.number)|\\(.url)\"",
        ],
    );
    if !out.ok {
        return None;
    }
    let line = out.stdout.trim();
    if line.is_empty() || line == "null|null" {
        return None;
    }
    let mut parts = line.splitn(2, '|');
    let num = parts.next()?.trim().to_string();
    let url = parts.next()?.trim().to_string();
    if num.is_empty() || num == "null" || url.is_empty() || url == "null" {
        return None;
    }
    Some((num, url))
}

/// 递归发现所有工作区根目录下的 Git 仓库（自动跳过常见大依赖目录）
pub fn discover_repos(roots: &[String], max_depth: usize, ignored: &[String]) -> Vec<PathBuf> {
    let skip_dirs: HashSet<&str> = [
        ".git",
        "node_modules",
        ".venv",
        "venv",
        "__pycache__",
        "dist",
        "build",
        "target",
        ".next",
        ".cache",
        "AppData",
    ]
    .into_iter()
    .collect();

    let ignored_norm: HashSet<String> = ignored
        .iter()
        .map(|s| s.replace('\\', "/").to_lowercase())
        .collect();

    let mut found = Vec::new();
    let mut seen = HashSet::new();

    for root_str in roots {
        let root = PathBuf::from(root_str);
        if !root.exists() {
            continue;
        }
        let walker = WalkDir::new(&root)
            .max_depth(max_depth)
            .into_iter()
            .filter_entry(|entry| {
                if !entry.file_type().is_dir() {
                    return false;
                }
                if entry.depth() == 0 {
                    return true;
                }
                let name = entry.file_name().to_string_lossy();
                if skip_dirs.contains(name.as_ref()) {
                    return false;
                }
                // 如果父目录本身已是 git 仓库，则不再深入其子目录
                if let Some(parent) = entry.path().parent() {
                    if parent != root && parent.join(".git").exists() {
                        return false;
                    }
                }
                true
            });

        for entry in walker.flatten() {
            let p = entry.path();
            if p.join(".git").exists() {
                let norm = p.to_string_lossy().replace('\\', "/").to_lowercase();
                if !ignored_norm.contains(&norm) && seen.insert(norm) {
                    found.push(p.to_path_buf());
                }
            }
        }
    }

    found.sort_by(|a, b| {
        let an = a.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let bn = b.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        an.cmp(&bn)
    });
    found
}

/// 计算目录或文件的总字节大小（用于超大文件门禁检查，对目录递归累加）
fn path_size_bytes(full_path: &Path) -> u64 {
    if !full_path.exists() {
        return 0;
    }
    if full_path.is_file() {
        return fs::metadata(full_path).map(|m| m.len()).unwrap_or(0);
    }
    WalkDir::new(full_path)
        .max_depth(4)
        .into_iter()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

fn rev_list_counts(repo_path: &Path, left: &str, right: &str) -> Option<(u32, u32)> {
    let range = format!("{left}...{right}");
    let out = run_git(repo_path, &["rev-list", "--left-right", "--count", &range]);
    if !out.ok {
        return None;
    }
    let parts: Vec<&str> = out.stdout.split_whitespace().collect();
    if parts.len() == 2 {
        let ahead = parts[0].parse::<u32>().ok()?;
        let behind = parts[1].parse::<u32>().ok()?;
        return Some((ahead, behind));
    }
    None
}

/// 全面检查单个仓库状态（可选先执行 git fetch --all --prune）
pub fn inspect_repo(repo_path: &Path, cfg: &AppConfig, do_fetch: bool) -> RepoSnapshot {
    let name = repo_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let path_str = repo_path.to_string_lossy().to_string();
    let checked_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let remotes_out = run_git(repo_path, &["remote"]);
    let remote_name = remotes_out
        .stdout
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|s| s.trim().to_string());

    let remote_url = remote_name.as_ref().and_then(|r| {
        let o = run_git(repo_path, &["remote", "get-url", r]);
        if o.ok && !o.stdout.is_empty() {
            Some(o.stdout.trim().to_string())
        } else {
            None
        }
    });

    let mut fetch_ok = true;
    let mut fetch_error = None;
    if do_fetch && remote_name.is_some() {
        let f = run_git(repo_path, &["fetch", "--all", "--prune"]);
        if !f.ok {
            fetch_ok = false;
            fetch_error = Some(if !f.stderr.is_empty() { f.stderr } else { f.stdout });
        }
    }

    let current_branch = {
        let b = run_git(repo_path, &["rev-parse", "--abbrev-ref", "HEAD"]);
        if b.ok && !b.stdout.is_empty() {
            b.stdout.trim().to_string()
        } else {
            "HEAD".to_string()
        }
    };

    // 解析未提交改动与文件体积
    let status_out = run_git(repo_path, &["status", "--porcelain"]);
    let mut dirty_files = Vec::new();
    for line in status_out.stdout.lines() {
        if line.len() < 4 {
            continue;
        }
        let code = line[..2].trim().to_string();
        let rel = line[3..].trim().trim_matches('"').to_string();
        let size_bytes = path_size_bytes(&repo_path.join(&rel));
        dirty_files.push(DirtyFile {
            status: if code.is_empty() { "M".to_string() } else { code },
            path: rel,
            size_bytes,
        });
    }

    // Stash 数量
    let stash_out = run_git(repo_path, &["stash", "list"]);
    let stash_count = stash_out
        .stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count();

    // 最新提交
    let head_log = run_git(repo_path, &["log", "-n", "1", "--format=%h|%cs|%s"]);
    let mut latest_hash = String::new();
    let mut latest_date = String::new();
    let mut latest_subject = String::new();
    if head_log.ok {
        let parts: Vec<&str> = head_log.stdout.splitn(3, '|').collect();
        if parts.len() == 3 {
            latest_hash = parts[0].to_string();
            latest_date = parts[1].to_string();
            latest_subject = parts[2].to_string();
        }
    }

    // 本地分支列表与跟踪关系
    let mut branches = Vec::new();
    let refs_out = run_git(
        repo_path,
        &[
            "for-each-ref",
            "--format=%(refname:short)|%(upstream:short)|%(objectname:short)|%(committerdate:short)|%(subject)",
            "refs/heads",
        ],
    );
    for line in refs_out.stdout.lines() {
        let parts: Vec<&str> = line.splitn(5, '|').collect();
        if parts.len() < 5 {
            continue;
        }
        let bname = parts[0].to_string();
        let upstream = if parts[1].is_empty() {
            None
        } else {
            Some(parts[1].to_string())
        };
        let (ahead, behind) = upstream
            .as_deref()
            .and_then(|u| rev_list_counts(repo_path, &bname, u))
            .unwrap_or((0, 0));

        branches.push(BranchSummary {
            is_current: bname == current_branch,
            name: bname,
            upstream,
            ahead,
            behind,
            latest_hash: parts[2].to_string(),
            latest_date: parts[3].to_string(),
            latest_subject: parts[4].to_string(),
        });
    }

    let default_branch = detect_default_branch(repo_path);
    let remote_default = format!("origin/{default_branch}");

    let (main_ahead, main_behind) =
        rev_list_counts(repo_path, &default_branch, &remote_default).unwrap_or((0, 0));

    let (pre_commit_ahead, pre_commit_behind) =
        rev_list_counts(repo_path, "pre-commit", "origin/pre-commit").unwrap_or((0, 0));

    // 判断 pre-commit 是否不含未合入主分支的真实改动（精准识别 Squash & Merge 后的伪分叉）
    let pre_commit_tree_matches_main = is_pre_commit_safely_merged(repo_path, &default_branch);

    // 拉取远程尚未合并的新提交摘要（最多 5 条）
    let mut remote_new_commits = Vec::new();
    if main_behind > 0 {
        let range = format!("{default_branch}..{remote_default}");
        let log_out = run_git(repo_path, &["log", "--oneline", "-n", "5", &range]);
        if log_out.ok {
            remote_new_commits = log_out
                .stdout
                .lines()
                .map(|s| s.to_string())
                .collect();
        }
    }

    // 邮箱与安全门禁评估
    let email_out = run_git(repo_path, &["config", "user.email"]);
    let configured_email = if email_out.ok {
        email_out.stdout.trim().to_string()
    } else {
        String::new()
    };

    let guardrails = evaluate_guardrails(
        repo_path,
        &configured_email,
        remote_url.as_deref(),
        &cfg.github_username,
        &dirty_files,
        cfg.max_file_size_mb,
    );

    // 综合 9 类健康状态判定
    let (health, mut health_summary) = classify_repo_health(
        remote_name.is_some(),
        guardrails.is_owned_remote,
        guardrails.passed,
        !dirty_files.is_empty(),
        main_ahead,
        main_behind,
        pre_commit_ahead,
        pre_commit_behind,
        pre_commit_tree_matches_main,
    );
    // 若远程 main 领先但本地 HEAD 或 pre-commit 文件树已与 origin/main 完全一致，
    // 说明这是本机刚通过 PR Squash & Merge 推送的更新，仅需快进本地 main 指针！
    if health == RepoHealth::FastForwardable && main_behind > 0 {
        let head_matches_remote = run_git(repo_path, &["diff", "--quiet", "HEAD", &remote_default]).ok;
        let pc_matches_remote = run_git(repo_path, &["rev-parse", "--verify", "refs/heads/pre-commit"]).ok
            && run_git(repo_path, &["diff", "--quiet", "pre-commit", &remote_default]).ok;
        if head_matches_remote || pc_matches_remote {
            health_summary = format!(
                "本机 PR 已合入远程 {default_branch}（代码一致，点“快进拉取”对齐本地 {default_branch} 指针）"
            );
        }
    }
    if !fetch_ok {
        health_summary = format!("远程 fetch 失败（显示上次缓存状态）：{health_summary}");
    }

    RepoSnapshot {
        name,
        path: path_str,
        current_branch,
        remote_name,
        remote_url,
        health,
        health_summary,
        main_ahead,
        main_behind,
        pre_commit_ahead,
        pre_commit_behind,
        pre_commit_tree_matches_main,
        dirty_files,
        stash_count,
        latest_hash,
        latest_date,
        latest_subject,
        remote_new_commits,
        branches,
        guardrails,
        fetch_ok,
        fetch_error,
        last_checked_at: checked_at,
    }
}

/// 纯函数：依据仓库各项指标确定唯一、可解释的健康状态（方便零回归单元测试）
#[allow(clippy::too_many_arguments)]
pub fn classify_repo_health(
    has_remote: bool,
    is_owned_remote: bool,
    guardrails_passed: bool,
    has_dirty: bool,
    main_ahead: u32,
    main_behind: u32,
    pre_commit_ahead: u32,
    pre_commit_behind: u32,
    pre_commit_tree_matches_main: bool,
) -> (RepoHealth, String) {
    if !has_remote {
        return (RepoHealth::LocalOnly, "仅本地仓库（未配置远程）".to_string());
    }
    if !is_owned_remote {
        if has_dirty {
            return (
                RepoHealth::UpstreamOnly,
                "第三方只读上游（含本地改动，禁止直推）".to_string(),
            );
        }
        if main_behind > 0 {
            return (
                RepoHealth::FastForwardable,
                format!("上游有 {} 个新提交可快进拉取", main_behind),
            );
        }
        return (RepoHealth::UpstreamOnly, "第三方上游仓库（已同步）".to_string());
    }

    let has_local_work = has_dirty || main_ahead > 0 || (pre_commit_ahead > 0 && !pre_commit_tree_matches_main);
    let has_remote_new = main_behind > 0;

    if has_local_work && has_remote_new {
        return (
            RepoHealth::BothChanged,
            format!("双端同时有变更（远程 +{}），需人工检查避免冲突", main_behind),
        );
    }

    if !guardrails_passed && has_local_work {
        return (
            RepoHealth::GuardrailBlocked,
            "触发安全门禁拦截（敏感文件 / 超大文件 / 非匿名邮箱）".to_string(),
        );
    }

    if has_remote_new {
        return (
            RepoHealth::FastForwardable,
            format!("远程 main 领先 {} 个提交，可一键安全快进", main_behind),
        );
    }

    if (pre_commit_ahead > 0 || pre_commit_behind > 0) && pre_commit_tree_matches_main && !has_dirty {
        return (
            RepoHealth::SquashDiverged,
            format!(
                "pre-commit 存在 Squash 伪分叉（+{} / -{}），文件树一致可安全对齐",
                pre_commit_ahead, pre_commit_behind
            ),
        );
    }

    if has_dirty {
        return (RepoHealth::LocalDirty, "存在本地未提交改动，可一键规范上云".to_string());
    }

    if main_ahead > 0 || pre_commit_ahead > 0 {
        return (
            RepoHealth::LocalAhead,
            format!("本地领先远程（main +{} / pre-commit +{}），待推送合并", main_ahead, pre_commit_ahead),
        );
    }

    (RepoHealth::Synced, "本地与远程完全同步".to_string())
}

/// 并发扫描工作区全部仓库
pub async fn scan_workspace(cfg: &AppConfig, do_fetch: bool) -> Vec<RepoSnapshot> {
    let repo_paths = discover_repos(&cfg.workspace_roots, cfg.max_scan_depth, &cfg.ignored_repo_paths);
    let mut handles = Vec::with_capacity(repo_paths.len());

    for path in repo_paths {
        let cfg_clone = cfg.clone();
        handles.push(tokio::task::spawn_blocking(move || {
            inspect_repo(&path, &cfg_clone, do_fetch)
        }));
    }

    let mut snapshots = Vec::new();
    for h in handles {
        if let Ok(snap) = h.await {
            snapshots.push(snap);
        }
    }
    snapshots
}

/// 在执行变更操作前打一个本地回滚锚点 refs/sync-backup/<ts>
pub fn create_backup_ref(repo_path: &Path, tag: &str) -> Option<String> {
    let head = run_git(repo_path, &["rev-parse", "HEAD"]);
    if !head.ok || head.stdout.is_empty() {
        return None;
    }
    let ts = Local::now().format("%Y%m%d-%H%M%S");
    let ref_name = format!("refs/sync-backup/{ts}-{tag}");
    let out = run_git(repo_path, &["update-ref", &ref_name, head.stdout.trim()]);
    if out.ok {
        Some(ref_name)
    } else {
        None
    }
}

/// 动作：仅拉取远程最新引用 (git fetch --all --prune)
pub fn fetch_repo(repo_path: &Path) -> ActionResult {
    let out = run_git(repo_path, &["fetch", "--all", "--prune"]);
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "fetch".to_string(),
        message: if out.ok {
            "已从远程拉取最新分支信息".to_string()
        } else {
            format!("Fetch 失败: {}", out.stderr)
        },
        logs: vec![out.stdout, out.stderr].into_iter().filter(|s| !s.is_empty()).collect(),
        pr_url: None,
        backup_ref: None,
    }
}

/// 动作：安全快进拉取主分支并无损对齐 pre-commit
/// - 若当前在 main/master：显式执行 `git merge --ff-only origin/<default>`（已同步则幂等成功）
/// - 若当前停在 pre-commit 且不含未合并改动：自动安全切回 main 并快进，避免裸 `git pull --ff-only` 撞上 Squash 伪分叉报错
/// - 若当前在其他分支：显式快进其上游跟踪分支
pub fn pull_ff_only(repo_path: &Path) -> ActionResult {
    let mut logs = Vec::new();
    let backup_ref = create_backup_ref(repo_path, "pull");

    let status = run_git(repo_path, &["status", "--porcelain"]);
    if !status.stdout.trim().is_empty() {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "pull_ff_only".to_string(),
            message: "工作区有未提交修改，已阻止自动拉取。请先提交或 Stash 暂存。".to_string(),
            logs,
            pr_url: None,
            backup_ref,
        };
    }

    let fetch = run_git(repo_path, &["fetch", "--all", "--prune"]);
    if !fetch.ok {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "pull_ff_only".to_string(),
            message: format!("拉取远程信息失败: {}", fetch.stderr),
            logs: vec![fetch.stderr],
            pr_url: None,
            backup_ref,
        };
    }

    let default_branch = detect_default_branch(repo_path);
    let remote_default = format!("origin/{default_branch}");
    let cur_branch = run_git(repo_path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .stdout
        .trim()
        .to_string();

    // 在拉取前记录 pre-commit 是否不含未合并真实改动（防止拉完 main 后树不同被误判）
    let pre_commit_safe_before = is_pre_commit_safely_merged(repo_path, &default_branch);

    // 若当前停留在已合入的 pre-commit，先安全切回主分支再快进，彻底避免撞上 Squash 伪分叉
    let target_branch = if cur_branch == "pre-commit" && pre_commit_safe_before {
        let co = run_git(repo_path, &["checkout", &default_branch]);
        if !co.ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "pull_ff_only".to_string(),
                message: format!("切回 {default_branch} 分支失败: {}", co.stderr),
                logs: vec![co.stderr],
                pr_url: None,
                backup_ref,
            };
        }
        logs.push(format!("当前 pre-commit 无未合并改动，已自动切回 {default_branch}"));
        default_branch.clone()
    } else {
        cur_branch.clone()
    };

    if target_branch == default_branch {
        if !run_git(repo_path, &["rev-parse", "--verify", &remote_default]).ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "pull_ff_only".to_string(),
                message: format!("未找到远程分支 {remote_default}"),
                logs,
                pr_url: None,
                backup_ref,
            };
        }

        let (ahead, behind) =
            rev_list_counts(repo_path, &default_branch, &remote_default).unwrap_or((0, 0));

        if ahead == 0 && behind == 0 {
            logs.push(format!("{default_branch} 已与 {remote_default} 保持最新一致"));
        } else if ahead > 0 && behind > 0 {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "pull_ff_only".to_string(),
                message: format!(
                    "{default_branch} 与 {remote_default} 真实分叉（本地 +{ahead} / 远程 -{behind}），无法 fast-forward，请检查提交差异后手动处理。"
                ),
                logs,
                pr_url: None,
                backup_ref,
            };
        } else if behind > 0 {
            let merge = run_git(repo_path, &["merge", "--ff-only", &remote_default]);
            if !merge.stdout.is_empty() {
                logs.push(merge.stdout.clone());
            }
            if !merge.stderr.is_empty() {
                logs.push(merge.stderr.clone());
            }
            if !merge.ok {
                return ActionResult {
                    ok: false,
                    repo_path: repo_path.to_string_lossy().to_string(),
                    action: "pull_ff_only".to_string(),
                    message: format!("快进合并 {remote_default} 失败: {}", merge.stderr),
                    logs,
                    pr_url: None,
                    backup_ref,
                };
            }
        }

        // 仅当 pre-commit 确实不含未合并改动时，安全同步本地 pre-commit
        let has_local_pc = run_git(repo_path, &["rev-parse", "--verify", "refs/heads/pre-commit"]).ok;
        if has_local_pc && (pre_commit_safe_before || is_pre_commit_safely_merged(repo_path, &default_branch)) {
            let has_remote_pc =
                run_git(repo_path, &["rev-parse", "--verify", "refs/remotes/origin/pre-commit"]).ok;
            // 若 origin/pre-commit 与最新 main 文件树一致，优先指向 origin/pre-commit 避免 tracking 差异，否则指向 main
            let pc_target = if has_remote_pc
                && run_git(repo_path, &["diff", "--quiet", &default_branch, "origin/pre-commit"]).ok
            {
                "origin/pre-commit"
            } else {
                default_branch.as_str()
            };
            let align = run_git(repo_path, &["branch", "-f", "pre-commit", pc_target]);
            if align.ok {
                logs.push(format!("已安全对齐本地 pre-commit -> {pc_target}"));
            }
        }

        return ActionResult {
            ok: true,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "pull_ff_only".to_string(),
            message: if behind > 0 {
                format!("已安全快进 {default_branch}（+{behind} 提交）并同步分支状态")
            } else {
                format!("{default_branch} 已是最新状态")
            },
            logs,
            pr_url: None,
            backup_ref,
        };
    }

    // 非主分支（如特性分支或含未合并改动的 pre-commit）：尝试快进其上游
    let upstream_out = run_git(
        repo_path,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    );
    if !upstream_out.ok || upstream_out.stdout.trim().is_empty() {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "pull_ff_only".to_string(),
            message: format!("当前分支 {target_branch} 未绑定远程跟踪分支，请切换至 {default_branch} 后拉取。"),
            logs,
            pr_url: None,
            backup_ref,
        };
    }
    let upstream = upstream_out.stdout.trim();
    let merge = run_git(repo_path, &["merge", "--ff-only", upstream]);
    if !merge.stdout.is_empty() {
        logs.push(merge.stdout.clone());
    }
    if !merge.stderr.is_empty() {
        logs.push(merge.stderr.clone());
    }
    if !merge.ok {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "pull_ff_only".to_string(),
            message: format!(
                "当前分支 {target_branch} 与 {upstream} 已分叉，无法 fast-forward：{}",
                merge.stderr
            ),
            logs,
            pr_url: None,
            backup_ref,
        };
    }

    ActionResult {
        ok: true,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "pull_ff_only".to_string(),
        message: format!("已安全快进 {target_branch} 至 {upstream}"),
        logs,
        pr_url: None,
        backup_ref,
    }
}

/// 动作：安全对齐 pre-commit（解决 Squash & Merge 导致的伪分叉）
pub fn align_pre_commit(repo_path: &Path, sync_remote: bool) -> ActionResult {
    let mut logs = Vec::new();
    let backup_ref = create_backup_ref(repo_path, "align-pc");

    // 校验当前工作区干净且 pre-commit 相比主分支没有未合并丢失内容
    let status = run_git(repo_path, &["status", "--porcelain"]);
    if !status.stdout.trim().is_empty() {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "align_pre_commit".to_string(),
            message: "工作区有未提交修改，拒绝重置 pre-commit 分支。".to_string(),
            logs,
            pr_url: None,
            backup_ref,
        };
    }

    let default_branch = detect_default_branch(repo_path);
    if !is_pre_commit_safely_merged(repo_path, &default_branch) {
        let cherry = run_git(repo_path, &["cherry", "-v", &default_branch, "pre-commit"]);
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "align_pre_commit".to_string(),
            message: format!("本地 pre-commit 含尚未合入 {default_branch} 的真实改动，已阻止覆盖对齐以防数据丢失。"),
            logs: vec![cherry.stdout],
            pr_url: None,
            backup_ref,
        };
    }

    let cur = run_git(repo_path, &["rev-parse", "--abbrev-ref", "HEAD"]).stdout;
    if cur.trim() == "pre-commit" {
        let reset = run_git(repo_path, &["reset", "--hard", &default_branch]);
        if !reset.ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "align_pre_commit".to_string(),
                message: format!("对齐失败: {}", reset.stderr),
                logs: vec![reset.stderr],
                pr_url: None,
                backup_ref,
            };
        }
    } else {
        let bf = run_git(repo_path, &["branch", "-f", "pre-commit", &default_branch]);
        if !bf.ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "align_pre_commit".to_string(),
                message: format!("对齐失败: {}", bf.stderr),
                logs: vec![bf.stderr],
                pr_url: None,
                backup_ref,
            };
        }
    }
    logs.push(format!("本地 pre-commit 已对齐到 {default_branch}"));

    if sync_remote {
        // 先尝试 fetch 刷新远端 pre-commit 引用，防止 --force-with-lease 偶发 stale info 失败
        let _ = run_git(repo_path, &["fetch", "origin", "pre-commit"]);
        let push = run_git(repo_path, &["push", "--force-with-lease", "-u", "origin", "pre-commit"]);
        if !push.ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "align_pre_commit".to_string(),
                message: format!("本地已对齐，但同步远程 pre-commit 失败: {}", push.stderr),
                logs,
                pr_url: None,
                backup_ref,
            };
        }
        logs.push(format!("远程 origin/pre-commit 已通过 --force-with-lease 对齐到 {default_branch}"));
    }

    ActionResult {
        ok: true,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "align_pre_commit".to_string(),
        message: "已完成 pre-commit 分支无损对齐".to_string(),
        logs,
        pr_url: None,
        backup_ref,
    }
}

/// 动作：在 pre-commit 分支暂存并提交（自动走门禁校验，绝不在 main 上直接提交）
pub fn stage_and_commit(
    repo_path: &Path,
    cfg: &AppConfig,
    commit_message: &str,
    selected_files: Option<Vec<String>>,
) -> ActionResult {
    let mut logs = Vec::new();
    let msg = commit_message.trim();
    if msg.is_empty() {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "commit".to_string(),
            message: "提交说明不能为空".to_string(),
            logs,
            pr_url: None,
            backup_ref: None,
        };
    }

    let snap = inspect_repo(repo_path, cfg, false);
    if !snap.guardrails.passed {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "commit".to_string(),
            message: "安全门禁未通过，已阻断提交（请先修复敏感文件、大文件或匿名邮箱问题）".to_string(),
            logs: snap.guardrails.issues.iter().map(|i| format!("[{}] {}", i.code, i.detail)).collect(),
            pr_url: None,
            backup_ref: None,
        };
    }

    let backup_ref = create_backup_ref(repo_path, "commit");

    let default_branch = detect_default_branch(repo_path);

    // 切到 pre-commit：
    // 若当前在主分支且旧 pre-commit 无未合并真实改动，直接使用 `checkout -B pre-commit` 无损移动指针，
    // 彻底避免工作区修改文件与陈旧 pre-commit 历史产生 checkout 冲突！
    if snap.current_branch != "pre-commit" {
        let has_pc = run_git(repo_path, &["rev-parse", "--verify", "refs/heads/pre-commit"]).ok;
        let pc_safely_merged = is_pre_commit_safely_merged(repo_path, &default_branch);
        let co = if !has_pc || (snap.current_branch == default_branch && pc_safely_merged) {
            run_git(repo_path, &["checkout", "-B", "pre-commit"])
        } else {
            run_git(repo_path, &["checkout", "pre-commit"])
        };
        if !co.ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "commit".to_string(),
                message: format!("切换到 pre-commit 分支失败: {}", co.stderr),
                logs: vec![co.stderr],
                pr_url: None,
                backup_ref,
            };
        }
        logs.push("已无损切换至 pre-commit 分支".to_string());
    }

    let add_out = match selected_files {
        Some(files) if !files.is_empty() => {
            let mut args = vec!["add", "--"];
            let refs: Vec<&str> = files.iter().map(|s| s.as_str()).collect();
            args.extend(refs);
            run_git(repo_path, &args)
        }
        _ => run_git(repo_path, &["add", "-A"]),
    };
    if !add_out.ok {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "commit".to_string(),
            message: format!("暂存文件失败: {}", add_out.stderr),
            logs: vec![add_out.stderr],
            pr_url: None,
            backup_ref,
        };
    }

    let commit_out = run_git(repo_path, &["commit", "-m", msg]);
    if !commit_out.stdout.is_empty() {
        logs.push(commit_out.stdout.clone());
    }
    if !commit_out.stderr.is_empty() {
        logs.push(commit_out.stderr.clone());
    }

    ActionResult {
        ok: commit_out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "commit".to_string(),
        message: if commit_out.ok {
            format!("已在 pre-commit 提交: {msg}")
        } else {
            format!("提交失败: {}", commit_out.stderr)
        },
        logs,
        pr_url: None,
        backup_ref,
    }
}

/// 动作：推送 pre-commit 分支至远程（严禁直推 main）
pub fn push_pre_commit(repo_path: &Path, cfg: &AppConfig) -> ActionResult {
    let snap = inspect_repo(repo_path, cfg, false);
    if !snap.guardrails.is_owned_remote {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "push".to_string(),
            message: "该仓库为第三方上游仓库，已拦截推送操作。".to_string(),
            logs: vec![],
            pr_url: None,
            backup_ref: None,
        };
    }
    let _ = run_git(repo_path, &["fetch", "origin", "pre-commit"]);
    let out = run_git(repo_path, &["push", "--force-with-lease", "-u", "origin", "pre-commit"]);
    let mut logs = Vec::new();
    if !out.stdout.is_empty() {
        logs.push(out.stdout.clone());
    }
    if !out.stderr.is_empty() {
        logs.push(out.stderr.clone());
    }
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "push".to_string(),
        message: if out.ok {
            "已推送 pre-commit 至 origin".to_string()
        } else {
            format!("推送 pre-commit 失败: {}", out.stderr)
        },
        logs,
        pr_url: None,
        backup_ref: None,
    }
}

/// 动作：创建 GitHub PR (pre-commit -> default_branch)；若已有打开中的 PR 则直接复用
pub fn create_pr(repo_path: &Path, title: &str, body: &str) -> ActionResult {
    if let Some((num, url)) = find_open_pre_commit_pr(repo_path) {
        return ActionResult {
            ok: true,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "create_pr".to_string(),
            message: format!("已存在打开中的 PR #{num}: {url}"),
            logs: vec![format!("复用已有 PR #{num}: {url}")],
            pr_url: Some(url),
            backup_ref: None,
        };
    }

    let default_branch = detect_default_branch(repo_path);
    let out = run_gh(
        repo_path,
        &[
            "pr",
            "create",
            "--base",
            &default_branch,
            "--head",
            "pre-commit",
            "--title",
            title,
            "--body",
            body,
        ],
    );
    let pr_url = if out.ok {
        out.stdout.lines().last().map(|s| s.trim().to_string())
    } else {
        None
    };
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "create_pr".to_string(),
        message: if out.ok {
            format!("已创建 PR: {}", pr_url.as_deref().unwrap_or(""))
        } else {
            format!("创建 PR 失败: {}", out.stderr)
        },
        logs: vec![out.stdout, out.stderr].into_iter().filter(|s| !s.is_empty()).collect(),
        pr_url,
        backup_ref: None,
    }
}

/// 动作：执行 PR Squash & Merge 并切回主分支快进对齐（精准按 OPEN PR 编号合并 + mergeability 自动重试）
pub fn merge_pr_squash(repo_path: &Path, subject: &str) -> ActionResult {
    let mut logs = Vec::new();
    let backup_ref = create_backup_ref(repo_path, "merge-pr");
    let default_branch = detect_default_branch(repo_path);
    let remote_default = format!("origin/{default_branch}");

    // 优先精准查找 OPEN PR 编号，彻底避免 `gh pr merge pre-commit` 在非当前分支或历史 PR 较多时误判失败
    let pr_target = find_open_pre_commit_pr(repo_path)
        .map(|(num, _)| num)
        .unwrap_or_else(|| "pre-commit".to_string());

    let run_merge = || {
        if subject.trim().is_empty() {
            run_gh(repo_path, &["pr", "merge", &pr_target, "--squash"])
        } else {
            run_gh(
                repo_path,
                &["pr", "merge", &pr_target, "--squash", "--subject", subject.trim()],
            )
        }
    };

    let mut merge_out = run_merge();
    if !merge_out.ok && merge_out.stderr.to_lowercase().contains("not mergeable") {
        // GitHub 刚创建 PR 时偶发仍在异步计算 mergeability，稍等 3 秒自动重试一次
        std::thread::sleep(std::time::Duration::from_secs(3));
        merge_out = run_merge();
    }

    if !merge_out.stdout.is_empty() {
        logs.push(merge_out.stdout.clone());
    }
    if !merge_out.stderr.is_empty() {
        logs.push(merge_out.stderr.clone());
    }
    if !merge_out.ok {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "merge_pr".to_string(),
            message: format!("PR Squash & Merge 失败: {}", merge_out.stderr),
            logs,
            pr_url: None,
            backup_ref,
        };
    }

    let fetch_res = run_git(repo_path, &["fetch", "origin", &default_branch]);
    if !fetch_res.ok {
        logs.push(format!("fetch {default_branch} 提示: {}", fetch_res.stderr));
    }
    let _ = run_git(repo_path, &["branch", "-f", &default_branch, &remote_default]);
    let co_main = run_git(repo_path, &["checkout", &default_branch]);
    if !co_main.ok {
        logs.push(format!("切回 {default_branch} 提示: {}", co_main.stderr));
    }
    let _ = run_git(repo_path, &["branch", "-f", "pre-commit", &default_branch]);
    let _ = run_git(repo_path, &["fetch", "origin", "pre-commit"]);
    let align_push = run_git(repo_path, &["push", "--force-with-lease", "origin", "pre-commit"]);
    if align_push.ok {
        logs.push(format!("已切回 {default_branch} 并同步对齐本地与远程 pre-commit"));
    } else {
        logs.push(format!("主分支已合并，但对齐远程 pre-commit 提示: {}", align_push.stderr));
    }

    ActionResult {
        ok: true,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "merge_pr".to_string(),
        message: format!("PR 已完成 Squash & Merge，{default_branch} 与 pre-commit 均已对齐"),
        logs,
        pr_url: None,
        backup_ref,
    }
}

/// 动作：按 tech-orator Skill 规范一键全流程推送合并
/// 流程：安全门禁 -> 自动快照 -> 切 pre-commit 提交 -> 若历史基线有 Squash 伪分叉则无锁 commit-tree 重建 -> 推送 -> 创建/复用 PR -> Squash & Merge -> 双分支对齐
pub fn governed_push_and_merge(
    repo_path: &Path,
    cfg: &AppConfig,
    commit_message: &str,
    selected_files: Option<Vec<String>>,
) -> ActionResult {
    let mut logs = Vec::new();
    let snap = inspect_repo(repo_path, cfg, true);

    if !snap.guardrails.is_owned_remote {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "governed_push_merge".to_string(),
            message: "该仓库不属于你的 GitHub 账号，已阻止自动推送与合并。".to_string(),
            logs,
            pr_url: None,
            backup_ref: None,
        };
    }

    if !snap.guardrails.passed {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "governed_push_merge".to_string(),
            message: "安全门禁未通过（敏感文件 / 超大文件 / 非匿名邮箱），已中止同步。".to_string(),
            logs: snap.guardrails.issues.iter().map(|i| format!("[{}] {}", i.code, i.detail)).collect(),
            pr_url: None,
            backup_ref: None,
        };
    }

    if snap.main_behind > 0 {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "governed_push_merge".to_string(),
            message: format!(
                "远程 main 领先 {} 个提交，为防冲突已停止自动推送。请先解决远程更新。",
                snap.main_behind
            ),
            logs,
            pr_url: None,
            backup_ref: None,
        };
    }

    let backup_ref = create_backup_ref(repo_path, "governed");
    if let Some(ref b) = backup_ref {
        logs.push(format!("已创建本地回滚锚点: {b}"));
    }

    let default_branch = detect_default_branch(repo_path);
    let remote_default = format!("origin/{default_branch}");

    // 记录操作前 pre-commit 与主分支是否树一致（方便判断旧 Squash 基线）
    let old_pc_matches_main = snap.pre_commit_tree_matches_main;
    let old_pc_sha = run_git(repo_path, &["rev-parse", "pre-commit"]).stdout;

    // Step 1: 如果有本地改动，先提交到 pre-commit；
    // 若无未提交改动但本地主分支领先 origin/<default>（误在 main 本地提交），自动将其无损迁移到 pre-commit 走 PR！
    let effective_msg = if commit_message.trim().is_empty() {
        format!("chore(sync): sync workspace changes ({})", Local::now().format("%Y-%m-%d %H:%M"))
    } else {
        commit_message.trim().to_string()
    };

    if !snap.dirty_files.is_empty() {
        let commit_res = stage_and_commit(repo_path, cfg, &effective_msg, selected_files);
        logs.extend(commit_res.logs);
        if !commit_res.ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "governed_push_merge".to_string(),
                message: commit_res.message,
                logs,
                pr_url: None,
                backup_ref,
            };
        }

        // 若原 pre-commit 停在旧 Squash Merge 哈希（与 main 树相同但哈希不同），用 commit-tree 无锁重建在 main 之上，彻底避免二进制文件锁与 PR 伪冲突！
        let main_sha = run_git(repo_path, &["rev-parse", &default_branch]).stdout;
        if old_pc_matches_main && !old_pc_sha.is_empty() && old_pc_sha.trim() != main_sha.trim() {
            let ct = run_git(
                repo_path,
                &["commit-tree", "HEAD^{tree}", "-p", &default_branch, "-m", &effective_msg],
            );
            if ct.ok && !ct.stdout.trim().is_empty() {
                let reset_soft = run_git(repo_path, &["reset", "--soft", ct.stdout.trim()]);
                if reset_soft.ok {
                    logs.push(format!("检测到历史 Squash 基线差异，已使用无锁 commit-tree 重建提交至最新 {default_branch} 之上"));
                }
            }
        }
    } else if snap.main_ahead > 0 {
        let _ = run_git(repo_path, &["branch", "-f", "pre-commit", &default_branch]);
        let _ = run_git(repo_path, &["checkout", "pre-commit"]);
        let _ = run_git(repo_path, &["branch", "-f", &default_branch, &remote_default]);
        logs.push(format!("已将本地 {default_branch} 领先提交无损迁移至 pre-commit，准备通过 PR 合并"));
    }

    // Step 2: 推送 pre-commit（先刷新 origin/pre-commit lease）
    let _ = run_git(repo_path, &["fetch", "origin", "pre-commit"]);
    let push_out = run_git(
        repo_path,
        &["push", "--force-with-lease", "-u", "origin", "pre-commit"],
    );
    if !push_out.ok {
        return ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "governed_push_merge".to_string(),
            message: format!("推送 pre-commit 失败: {}", push_out.stderr),
            logs,
            pr_url: None,
            backup_ref,
        };
    }
    logs.push("已推送 pre-commit 到 origin".to_string());

    // Step 3: 精准检查是否已有打开中的 PR，否则创建新 PR
    let pr_url = if let Some((num, u)) = find_open_pre_commit_pr(repo_path) {
        logs.push(format!("复用已有打开中的 PR #{num}: {u}"));
        Some(u)
    } else {
        let pr_body = format!("Synced via RepoSync following `pre-commit -> PR Squash & Merge` workflow.\n\n- Commit: `{effective_msg}`");
        let pr_res = create_pr(repo_path, &effective_msg, &pr_body);
        logs.extend(pr_res.logs);
        if !pr_res.ok {
            return ActionResult {
                ok: false,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "governed_push_merge".to_string(),
                message: pr_res.message,
                logs,
                pr_url: None,
                backup_ref,
            };
        }
        pr_res.pr_url
    };

    // 等待 GitHub 计算 PR 可合并状态
    std::thread::sleep(std::time::Duration::from_secs(2));

    // Step 4: 执行 PR Squash & Merge 并对齐双分支
    let merge_res = merge_pr_squash(repo_path, &effective_msg);
    logs.extend(merge_res.logs);

    ActionResult {
        ok: merge_res.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "governed_push_merge".to_string(),
        message: if merge_res.ok {
            "已完成 pre-commit → PR Squash & Merge → 双分支全对齐".to_string()
        } else {
            merge_res.message
        },
        logs,
        pr_url,
        backup_ref,
    }
}

/// 动作：切换或新建分支
pub fn checkout_branch(repo_path: &Path, branch: &str, create_new: bool) -> ActionResult {
    let args = if create_new {
        vec!["checkout", "-b", branch]
    } else {
        vec!["checkout", branch]
    };
    let out = run_git(repo_path, &args);
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "checkout".to_string(),
        message: if out.ok {
            format!("已切换至分支 {branch}")
        } else {
            format!("切换分支失败: {}", out.stderr)
        },
        logs: vec![out.stdout, out.stderr].into_iter().filter(|s| !s.is_empty()).collect(),
        pr_url: None,
        backup_ref: None,
    }
}

/// 动作：Stash 暂存 / 恢复 / 删除 / 列表
pub fn stash_push(repo_path: &Path, message: &str) -> ActionResult {
    let msg = if message.trim().is_empty() {
        format!("reposync-stash-{}", Local::now().format("%Y%m%d-%H%M"))
    } else {
        message.trim().to_string()
    };
    let out = run_git(repo_path, &["stash", "push", "-u", "-m", &msg]);
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "stash_push".to_string(),
        message: if out.ok {
            format!("已暂存工作区修改: {msg}")
        } else {
            format!("Stash 失败: {}", out.stderr)
        },
        logs: vec![out.stdout, out.stderr].into_iter().filter(|s| !s.is_empty()).collect(),
        pr_url: None,
        backup_ref: None,
    }
}

pub fn stash_pop(repo_path: &Path, index: usize) -> ActionResult {
    let target = format!("stash@{{{index}}}");
    let out = run_git(repo_path, &["stash", "pop", &target]);
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "stash_pop".to_string(),
        message: if out.ok {
            format!("已恢复并弹出 {target}")
        } else {
            format!("恢复 Stash 失败: {}", out.stderr)
        },
        logs: vec![out.stdout, out.stderr].into_iter().filter(|s| !s.is_empty()).collect(),
        pr_url: None,
        backup_ref: None,
    }
}

pub fn stash_drop(repo_path: &Path, index: usize) -> ActionResult {
    let target = format!("stash@{{{index}}}");
    let out = run_git(repo_path, &["stash", "drop", &target]);
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "stash_drop".to_string(),
        message: if out.ok {
            format!("已删除 {target}")
        } else {
            format!("删除 Stash 失败: {}", out.stderr)
        },
        logs: vec![out.stdout, out.stderr].into_iter().filter(|s| !s.is_empty()).collect(),
        pr_url: None,
        backup_ref: None,
    }
}

pub fn list_stashes(repo_path: &Path) -> Vec<StashEntry> {
    let out = run_git(repo_path, &["stash", "list", "--format=%gd|%cs|%gs"]);
    out.stdout
        .lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            let p: Vec<&str> = line.splitn(3, '|').collect();
            if p.len() == 3 {
                Some(StashEntry {
                    index: idx,
                    ref_name: p[0].to_string(),
                    date: p[1].to_string(),
                    message: p[2].to_string(),
                })
            } else {
                None
            }
        })
        .collect()
}

pub fn get_commit_log(repo_path: &Path, limit: usize) -> Vec<CommitEntry> {
    let lim = format!("-n{limit}");
    let out = run_git(repo_path, &["log", &lim, "--format=%H|%h|%an|%cs|%s"]);
    out.stdout
        .lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.splitn(5, '|').collect();
            if p.len() == 5 {
                Some(CommitEntry {
                    hash: p[0].to_string(),
                    short_hash: p[1].to_string(),
                    author: p[2].to_string(),
                    date: p[3].to_string(),
                    subject: p[4].to_string(),
                })
            } else {
                None
            }
        })
        .collect()
}

pub fn get_repo_diff(repo_path: &Path, file_path: Option<&str>) -> String {
    let mut args = vec!["diff", "HEAD"];
    if let Some(fp) = file_path {
        args.push("--");
        args.push(fp);
    }
    let out = run_git(repo_path, &args);
    if !out.stdout.is_empty() {
        out.stdout
    } else {
        let status = run_git(repo_path, &["status", "--short"]);
        if status.stdout.is_empty() {
            "当前工作区干净，无未提交差异。".to_string()
        } else {
            format!("（未跟踪文件或二进制改动摘要）\n{}", status.stdout)
        }
    }
}

pub fn list_backups(repo_path: &Path) -> Vec<BackupRef> {
    let out = run_git(
        repo_path,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)|%(refname:short)|%(objectname:short)|%(committerdate:iso8601)",
            "refs/sync-backup",
        ],
    );
    out.stdout
        .lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.splitn(4, '|').collect();
            if p.len() == 4 {
                Some(BackupRef {
                    ref_name: p[0].to_string(),
                    short_name: p[1].to_string(),
                    commit_hash: p[2].to_string(),
                    created_at: p[3].to_string(),
                })
            } else {
                None
            }
        })
        .collect()
}

/// 回滚到指定本地同步快照（使用 --keep 保护未提交改动，安全不丢数据）
pub fn rollback_to_backup(repo_path: &Path, ref_name: &str) -> ActionResult {
    let out = run_git(repo_path, &["reset", "--keep", ref_name]);
    ActionResult {
        ok: out.ok,
        repo_path: repo_path.to_string_lossy().to_string(),
        action: "rollback".to_string(),
        message: if out.ok {
            format!("已安全回滚当前分支至快照 {ref_name}")
        } else {
            format!("回滚失败（可能存在冲突的未提交改动）: {}", out.stderr)
        },
        logs: vec![out.stdout, out.stderr].into_iter().filter(|s| !s.is_empty()).collect(),
        pr_url: None,
        backup_ref: None,
    }
}

/// 一键安装 Git 治理钩子并配置匿名邮箱 + 跨平台卫生（filemode=false / quotepath=false）
pub fn setup_repo_guardrails(repo_path: &Path, cfg: &AppConfig) -> ActionResult {
    let mut logs = Vec::new();
    if !cfg.github_username.trim().is_empty() {
        let _ = run_git(repo_path, &["config", "user.name", cfg.github_username.trim()]);
        logs.push(format!("已设置 user.name = {}", cfg.github_username.trim()));
    }
    if !cfg.noreply_email.trim().is_empty() {
        let _ = run_git(repo_path, &["config", "user.email", cfg.noreply_email.trim()]);
        logs.push(format!("已设置匿名邮箱 user.email = {}", cfg.noreply_email.trim()));
    }
    let _ = run_git(repo_path, &["config", "core.filemode", "false"]);
    let _ = run_git(repo_path, &["config", "core.quotepath", "false"]);
    logs.push("已开启跨平台卫生配置（core.filemode=false, core.quotepath=false）".to_string());

    match install_hooks(repo_path) {
        Ok(hook_logs) => {
            logs.extend(hook_logs);
            ActionResult {
                ok: true,
                repo_path: repo_path.to_string_lossy().to_string(),
                action: "install_guardrails".to_string(),
                message: "已安装 pre-commit / pre-push 治理钩子并修正匿名邮箱与跨平台配置".to_string(),
                logs,
                pr_url: None,
                backup_ref: None,
            }
        }
        Err(e) => ActionResult {
            ok: false,
            repo_path: repo_path.to_string_lossy().to_string(),
            action: "install_guardrails".to_string(),
            message: e,
            logs,
            pr_url: None,
            backup_ref: None,
        },
    }
}

/// 生成双机到达模式（Arrive Mode）Dry-Run 计划
pub fn build_arrive_plan(snapshots: &[RepoSnapshot]) -> Vec<SyncPlanItem> {
    snapshots
        .iter()
        .filter_map(|s| match s.health {
            RepoHealth::FastForwardable => Some(SyncPlanItem {
                repo_name: s.name.clone(),
                repo_path: s.path.clone(),
                health: s.health.clone(),
                planned_action: format!("快进拉取 (拉取 {} 个新提交)", s.main_behind),
                category: "pull".to_string(),
                safe: true,
                reason: s.health_summary.clone(),
                suggested_commit_message: None,
            }),
            RepoHealth::SquashDiverged => Some(SyncPlanItem {
                repo_name: s.name.clone(),
                repo_path: s.path.clone(),
                health: s.health.clone(),
                planned_action: "双端对齐 pre-commit → main".to_string(),
                category: "align".to_string(),
                safe: true,
                reason: "pre-commit 与主分支文件树一致，可无损消除 Squash 伪分叉".to_string(),
                suggested_commit_message: None,
            }),
            RepoHealth::BothChanged => Some(SyncPlanItem {
                repo_name: s.name.clone(),
                repo_path: s.path.clone(),
                health: s.health.clone(),
                planned_action: "跳过（需人工决策）".to_string(),
                category: "skip".to_string(),
                safe: false,
                reason: s.health_summary.clone(),
                suggested_commit_message: None,
            }),
            _ => None,
        })
        .collect()
}

/// 生成双机离开模式（Leave Mode）Dry-Run 计划
pub fn build_leave_plan(snapshots: &[RepoSnapshot]) -> Vec<SyncPlanItem> {
    snapshots
        .iter()
        .filter_map(|s| match s.health {
            RepoHealth::LocalDirty | RepoHealth::LocalAhead => {
                let msg = format!(
                    "chore(sync): update {} ({} files)",
                    s.name,
                    s.dirty_files.len().max(1)
                );
                Some(SyncPlanItem {
                    repo_name: s.name.clone(),
                    repo_path: s.path.clone(),
                    health: s.health.clone(),
                    planned_action: "pre-commit → PR Squash & Merge → 双分支对齐".to_string(),
                    category: "push".to_string(),
                    safe: true,
                    reason: format!("待提交文件 {} 个，安全门禁通过", s.dirty_files.len()),
                    suggested_commit_message: Some(msg),
                })
            }
            RepoHealth::GuardrailBlocked | RepoHealth::BothChanged => Some(SyncPlanItem {
                repo_name: s.name.clone(),
                repo_path: s.path.clone(),
                health: s.health.clone(),
                planned_action: "已拦截（需先人工处理）".to_string(),
                category: "skip".to_string(),
                safe: false,
                reason: s.health_summary.clone(),
                suggested_commit_message: None,
            }),
            _ => None,
        })
        .collect()
}

/// 傻瓜式一键智能同步计划（自动汇总全部可拉取、可对齐、可推送与需跳过的仓库）
pub fn build_smart_plan(snapshots: &[RepoSnapshot]) -> Vec<SyncPlanItem> {
    let mut items = Vec::new();
    for s in snapshots {
        match s.health {
            RepoHealth::FastForwardable => items.push(SyncPlanItem {
                repo_name: s.name.clone(),
                repo_path: s.path.clone(),
                health: s.health.clone(),
                planned_action: format!("安全快进拉取 (+{} 提交)", s.main_behind),
                category: "pull".to_string(),
                safe: true,
                reason: s.health_summary.clone(),
                suggested_commit_message: None,
            }),
            RepoHealth::SquashDiverged => items.push(SyncPlanItem {
                repo_name: s.name.clone(),
                repo_path: s.path.clone(),
                health: s.health.clone(),
                planned_action: "双端消除 Squash 伪分叉".to_string(),
                category: "align".to_string(),
                safe: true,
                reason: "文件树完全一致，将对齐本地与远程 pre-commit".to_string(),
                suggested_commit_message: None,
            }),
            RepoHealth::LocalDirty | RepoHealth::LocalAhead => {
                let msg = format!(
                    "chore(sync): update {} ({} files)",
                    s.name,
                    s.dirty_files.len().max(1)
                );
                items.push(SyncPlanItem {
                    repo_name: s.name.clone(),
                    repo_path: s.path.clone(),
                    health: s.health.clone(),
                    planned_action: "规范推送并 Squash 合并 PR".to_string(),
                    category: "push".to_string(),
                    safe: true,
                    reason: format!("变更 {} 文件，已通过安全门禁", s.dirty_files.len()),
                    suggested_commit_message: Some(msg),
                });
            }
            RepoHealth::BothChanged | RepoHealth::GuardrailBlocked => items.push(SyncPlanItem {
                repo_name: s.name.clone(),
                repo_path: s.path.clone(),
                health: s.health.clone(),
                planned_action: "自动跳过保护".to_string(),
                category: "skip".to_string(),
                safe: false,
                reason: s.health_summary.clone(),
                suggested_commit_message: None,
            }),
            _ => {}
        }
    }
    items
}

/// 在系统文件管理器中打开仓库目录
pub fn open_in_file_manager(repo_path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(repo_path)
            .spawn()
            .map_err(|e| format!("无法打开资源管理器: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(repo_path)
            .spawn()
            .map_err(|e| format!("无法打开 Finder: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(repo_path)
            .spawn()
            .map_err(|e| format!("无法打开文件管理器: {e}"))?;
    }
    Ok(())
}

/// 在系统终端中打开仓库目录
pub fn open_in_terminal(repo_path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        // 优先尝试 Windows Terminal (wt)，否则回退到 PowerShell
        let wt = Command::new("wt").args(["-d", &repo_path.to_string_lossy()]).spawn();
        if wt.is_err() {
            Command::new("cmd")
                .args(["/c", "start", "powershell", "-NoExit", "-Command", &format!("Set-Location '{}'", repo_path.display())])
                .spawn()
                .map_err(|e| format!("无法打开终端: {e}"))?;
        }
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Terminal", &repo_path.to_string_lossy()])
            .spawn()
            .map_err(|e| format!("无法打开 Terminal: {e}"))?;
    }
    Ok(())
}

/// 在默认浏览器中打开 GitHub 仓库主页
pub fn open_on_github(remote_url: &str) -> Result<(), String> {
    let https_url = if let Some(rest) = remote_url.strip_prefix("git@github.com:") {
        format!("https://github.com/{}", rest.trim_end_matches(".git"))
    } else {
        remote_url.trim_end_matches(".git").to_string()
    };

    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/c", "start", "", &https_url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("无法打开浏览器: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&https_url)
            .spawn()
            .map_err(|e| format!("无法打开浏览器: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_dual_machine_states_correctly() {
        assert_eq!(
            classify_repo_health(false, false, true, false, 0, 0, 0, 0, true).0,
            RepoHealth::LocalOnly
        );
        assert_eq!(
            classify_repo_health(true, false, true, true, 0, 0, 0, 0, true).0,
            RepoHealth::UpstreamOnly
        );
        assert_eq!(
            classify_repo_health(true, true, true, false, 0, 2, 1, 3, true).0,
            RepoHealth::FastForwardable
        );
        assert_eq!(
            classify_repo_health(true, true, true, false, 0, 0, 1, 2, true).0,
            RepoHealth::SquashDiverged
        );
        assert_eq!(
            classify_repo_health(true, true, true, true, 0, 1, 0, 0, true).0,
            RepoHealth::BothChanged
        );
        assert_eq!(
            classify_repo_health(true, true, false, true, 0, 0, 0, 0, true).0,
            RepoHealth::GuardrailBlocked
        );
        assert_eq!(
            classify_repo_health(true, true, true, true, 0, 0, 0, 0, true).0,
            RepoHealth::LocalDirty
        );
        assert_eq!(
            classify_repo_health(true, true, true, false, 0, 0, 0, 0, true).0,
            RepoHealth::Synced
        );
    }

    #[test]
    fn pull_ff_only_succeeds_from_merged_pre_commit_and_blocks_unmerged_align() {
        let root = std::env::temp_dir().join("reposync_git_engine_regression");
        let remote = root.join("remote.git");
        let local = root.join("local");
        let other = root.join("other");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&remote).unwrap();

        assert!(run_git(&remote, &["init", "--bare", "-b", "main"]).ok);
        fs::create_dir_all(&local).unwrap();
        assert!(run_git(&local, &["init", "-b", "main"]).ok);
        assert!(run_git(&local, &["config", "user.name", "tester"]).ok);
        assert!(run_git(&local, &["config", "user.email", "1+tester@users.noreply.github.com"]).ok);
        assert!(run_git(&local, &["remote", "add", "origin", remote.to_str().unwrap()]).ok);

        fs::write(local.join("a.txt"), "v1\n").unwrap();
        assert!(run_git(&local, &["add", "-A"]).ok);
        assert!(run_git(&local, &["commit", "-m", "init"]).ok);
        assert!(run_git(&local, &["push", "-u", "origin", "main"]).ok);
        assert!(run_git(&local, &["checkout", "-b", "pre-commit"]).ok);
        assert!(run_git(&local, &["push", "-u", "origin", "pre-commit"]).ok);

        // 模拟另一台电脑推进 origin/main（如完成 PR Squash & Merge）
        let clone_out = Command::new("git")
            .args(["clone", remote.to_str().unwrap(), other.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(clone_out.status.success());
        assert!(run_git(&other, &["config", "user.name", "tester"]).ok);
        assert!(run_git(&other, &["config", "user.email", "1+tester@users.noreply.github.com"]).ok);
        fs::write(other.join("a.txt"), "v2\n").unwrap();
        assert!(run_git(&other, &["add", "-A"]).ok);
        assert!(run_git(&other, &["commit", "-m", "squash pr"]).ok);
        assert!(run_git(&other, &["push", "origin", "main"]).ok);

        // 本机当前停留在旧 pre-commit（无未合并改动），执行 pull_ff_only 必须自动切回 main 并成功快进
        let res = pull_ff_only(&local);
        assert!(res.ok, "expected pull_ff_only to succeed, got: {}", res.message);
        assert_eq!(run_git(&local, &["rev-parse", "--abbrev-ref", "HEAD"]).stdout.trim(), "main");
        assert_eq!(fs::read_to_string(local.join("a.txt")).unwrap().trim(), "v2");

        // 再次调用 pull_ff_only 必须幂等成功（绝不误报“无法 fast-forward”）
        let res2 = pull_ff_only(&local);
        assert!(res2.ok, "expected idempotent pull_ff_only to succeed: {}", res2.message);

        // 若 pre-commit 与 origin/pre-commit 分叉且树一致，执行 align_pre_commit(sync_remote=true) 必须双端归零
        assert!(run_git(&local, &["checkout", "main"]).ok);
        assert!(run_git(&local, &["branch", "-f", "pre-commit", "main"]).ok);
        let align_res = align_pre_commit(&local, true);
        assert!(align_res.ok, "align_pre_commit(true) failed: {}", align_res.message);
        let (_ahead, behind) = rev_list_counts(&local, "pre-commit", "origin/pre-commit").unwrap();
        assert_eq!(behind, 0, "origin/pre-commit must be aligned to main");

        // 若 pre-commit 存在真实未合并新提交，align_pre_commit 必须拦截保护数据
        assert!(run_git(&local, &["checkout", "pre-commit"]).ok);
        fs::write(local.join("unmerged.txt"), "wip\n").unwrap();
        assert!(run_git(&local, &["add", "-A"]).ok);
        assert!(run_git(&local, &["commit", "-m", "local wip"]).ok);
        let blocked = align_pre_commit(&local, false);
        assert!(!blocked.ok, "align_pre_commit must block when pre-commit has unmerged commits");

        let _ = fs::remove_dir_all(&root);
    }
}
