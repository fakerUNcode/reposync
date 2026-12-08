//! 全局 Skill 仓库扫描与安全快进更新引擎（集成自会话 83f6c6b7 的 global skill updater）
//!
//! 核心机制：
//! 1. 扫描全局技能目录（~/.gemini/config/skills、~/.gemini/antigravity/skills、~/.agents/skills、
//!    Windows D:\office-tools\dev tool\external-skills 或 macOS ~/external-skills）。
//! 2. 对挂载目录（NTFS Junction / macOS Symlink）执行 canonicalize 解析真实磁盘路径，并向上遍历定位 `.git` 根仓库。
//! 3. 合并挂载在同一 Git 仓库下的多个 Skill 名称，避免重复拉取。
//! 4. 严格遵循安全守则：跳过有未提交修改的脏仓库（skipped-dirty），更新前创建 refs/sync-backup/* 回滚点，
//!    使用 `-c http.sslbackend=openssl` + 低速容错参数执行 `git pull --ff-only`。

use crate::git_engine::create_backup_ref;
use crate::models::{AppConfig, SkillSnapshot, SkillStatus, SkillUpdateReport};
use chrono::Local;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

struct GitRes {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn run_git_skill(repo_path: &Path, args: &[&str]) -> GitRes {
    let mut cmd = Command::new("git");
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .arg("-c")
        .arg("http.version=HTTP/1.1");

    #[cfg(target_os = "windows")]
    cmd.arg("-c").arg("http.sslbackend=openssl");

    cmd.args(args)
        .current_dir(repo_path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_HTTP_LOW_SPEED_LIMIT", "1000")
        .env("GIT_HTTP_LOW_SPEED_TIME", "25")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o ConnectTimeout=10");

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) => GitRes {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).trim_end().to_string(),
        },
        Err(e) => GitRes {
            ok: false,
            stdout: String::new(),
            stderr: format!("无法执行 git: {e}"),
        },
    }
}

/// 去除 Windows \\?\ UNC 长路径前缀以便前端展示干净路径
fn clean_display_path(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    {
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return stripped.to_string();
        }
    }
    s
}

/// 穿透 Junction / Symlink 向上查找最近的 .git 仓库根目录
pub fn find_git_root(path: &Path) -> (Option<PathBuf>, bool) {
    let raw_meta = fs::symlink_metadata(path).ok();
    let is_link = raw_meta
        .as_ref()
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false);

    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut moved_across_link = is_link;
    if !moved_across_link {
        let orig_clean = clean_display_path(path).to_lowercase();
        let res_clean = clean_display_path(&resolved).to_lowercase();
        if orig_clean != res_clean {
            moved_across_link = true;
        }
    }

    let mut cur: Option<&Path> = Some(&resolved);
    while let Some(dir) = cur {
        if dir.join(".git").exists() {
            return (Some(dir.to_path_buf()), moved_across_link);
        }
        cur = dir.parent();
    }
    (None, moved_across_link)
}

fn rev_counts(repo_path: &Path) -> Option<(u32, u32)> {
    let out = run_git_skill(repo_path, &["rev-list", "--left-right", "--count", "HEAD...@{u}"]);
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

/// 纯函数：根据仓库状态判定 SkillStatus
pub fn classify_skill_status(
    has_git: bool,
    dirty_count: usize,
    ahead: u32,
    behind: u32,
    fetch_ok: bool,
) -> (SkillStatus, String) {
    if !has_git {
        return (
            SkillStatus::LocalStatic,
            "本地静态技能目录（未绑定 Git 远程，需手动更新或挂载为外置仓库）".to_string(),
        );
    }
    if dirty_count > 0 {
        return (
            SkillStatus::SkippedDirty,
            format!("存在 {} 个未提交改动，自动更新时会安全跳过以防覆盖", dirty_count),
        );
    }
    if !fetch_ok {
        return (
            SkillStatus::Attention,
            "远程 fetch 失败，请检查网络或仓库凭证".to_string(),
        );
    }
    if ahead > 0 && behind > 0 {
        return (
            SkillStatus::Attention,
            format!("本地领先 {} / 落后 {}，存在分叉需手动处理", ahead, behind),
        );
    }
    if behind > 0 {
        return (
            SkillStatus::UpdateAvailable,
            format!("上游有 {} 个新提交可安全快进更新", behind),
        );
    }
    if ahead > 0 {
        return (
            SkillStatus::Attention,
            format!("本地领先上游 {} 个提交（已跳过自动拉取）", ahead),
        );
    }
    (SkillStatus::UpToDate, "已与上游保持最新一致".to_string())
}

struct DiscoveredSkillGroup {
    names: BTreeSet<String>,
    mounts: BTreeSet<String>,
    is_linked: bool,
}

/// 扫描全部配置的全局 Skill 根目录并按底层 Git 仓库聚合体检
pub async fn scan_global_skills(cfg: &AppConfig, do_fetch: bool) -> Vec<SkillSnapshot> {
    let roots = cfg.skill_roots.clone();
    tokio::task::spawn_blocking(move || scan_global_skills_sync(&roots, do_fetch))
        .await
        .unwrap_or_default()
}

pub fn scan_global_skills_sync(roots: &[String], do_fetch: bool) -> Vec<SkillSnapshot> {
    let mut git_groups: BTreeMap<String, DiscoveredSkillGroup> = BTreeMap::new();
    let mut static_skills: Vec<(String, String)> = Vec::new();
    let mut seen_mounts: BTreeSet<String> = BTreeSet::new();

    for root_str in roots {
        let root = Path::new(root_str);
        if !root.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let child = entry.path();
            if !child.is_dir() {
                continue;
            }
            let dir_name = child
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if dir_name.starts_with('.') {
                continue;
            }
            let mount_clean = clean_display_path(&child);
            if !seen_mounts.insert(mount_clean.to_lowercase()) {
                continue;
            }

            let (git_root_opt, is_linked) = find_git_root(&child);
            if let Some(git_root) = git_root_opt {
                let key = clean_display_path(&git_root);
                let grp = git_groups.entry(key).or_insert_with(|| DiscoveredSkillGroup {
                    names: BTreeSet::new(),
                    mounts: BTreeSet::new(),
                    is_linked,
                });
                grp.names.insert(dir_name);
                grp.mounts.insert(mount_clean);
                grp.is_linked = grp.is_linked || is_linked;
            } else if child.join("SKILL.md").is_file() {
                static_skills.push((dir_name, mount_clean));
            }
        }
    }

    let checked_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut results = Vec::new();

    for (repo_root_str, grp) in git_groups {
        let repo_path = Path::new(&repo_root_str);
        let fetch_ok = if do_fetch {
            run_git_skill(repo_path, &["fetch", "--all", "--prune"]).ok
        } else {
            true
        };

        let remote_url = {
            let o = run_git_skill(repo_path, &["remote", "get-url", "origin"]);
            if o.ok && !o.stdout.is_empty() {
                Some(o.stdout.trim().to_string())
            } else {
                None
            }
        };

        let current_branch = {
            let b = run_git_skill(repo_path, &["rev-parse", "--abbrev-ref", "HEAD"]);
            if b.ok && !b.stdout.is_empty() {
                b.stdout.trim().to_string()
            } else {
                "HEAD".to_string()
            }
        };

        let dirty_count = run_git_skill(repo_path, &["status", "--porcelain"])
            .stdout
            .lines()
            .filter(|l| !l.trim().is_empty())
            .count();

        let (ahead, behind) = rev_counts(repo_path).unwrap_or((0, 0));

        let head_log = run_git_skill(repo_path, &["log", "-n", "1", "--format=%h|%cs|%s"]);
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

        let (status, status_detail) =
            classify_skill_status(true, dirty_count, ahead, behind, fetch_ok);

        results.push(SkillSnapshot {
            skill_names: grp.names.into_iter().collect(),
            mount_paths: grp.mounts.into_iter().collect(),
            repo_root: Some(repo_root_str),
            remote_url,
            current_branch,
            ahead,
            behind,
            dirty_count,
            is_linked_mount: grp.is_linked,
            latest_hash,
            latest_date,
            latest_subject,
            status,
            status_detail,
            fetch_ok,
            last_checked_at: checked_at.clone(),
        });
    }

    for (name, mount_path) in static_skills {
        results.push(SkillSnapshot {
            skill_names: vec![name],
            mount_paths: vec![mount_path],
            repo_root: None,
            remote_url: None,
            current_branch: "static".to_string(),
            ahead: 0,
            behind: 0,
            dirty_count: 0,
            is_linked_mount: false,
            latest_hash: "-".to_string(),
            latest_date: "-".to_string(),
            latest_subject: "内置/独立 SKILL.md 目录".to_string(),
            status: SkillStatus::LocalStatic,
            status_detail: "未绑定 Git 仓库（内置或手动放置目录）".to_string(),
            fetch_ok: true,
            last_checked_at: checked_at.clone(),
        });
    }

    results
}

/// 对单个 Git 托管 Skill 仓库执行安全 `pull --ff-only`（含脏工作区拦截与快照保护）
pub fn update_skill_repo(
    repo_root: &str,
    skills: Vec<String>,
    dry_run: bool,
) -> SkillUpdateReport {
    let repo_path = Path::new(repo_root);
    let dirty_count = run_git_skill(repo_path, &["status", "--porcelain"])
        .stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count();

    if dirty_count > 0 {
        return SkillUpdateReport {
            repo_root: repo_root.to_string(),
            skills,
            status: "skipped-dirty".to_string(),
            detail: format!("工作区有 {} 个未提交改动，已安全跳过", dirty_count),
            backup_ref: None,
        };
    }

    if dry_run {
        return SkillUpdateReport {
            repo_root: repo_root.to_string(),
            skills,
            status: "would-pull".to_string(),
            detail: "将执行 git pull --ff-only（前置创建 refs/sync-backup 快照）".to_string(),
            backup_ref: None,
        };
    }

    let backup_ref = create_backup_ref(repo_path, "skill");
    let pull = run_git_skill(repo_path, &["pull", "--ff-only"]);
    let combined = if !pull.stdout.is_empty() {
        pull.stdout
    } else {
        pull.stderr
    };
    let status = if pull.ok {
        if combined.contains("Already up to date") || combined.contains("已经是最新的") {
            "up-to-date".to_string()
        } else {
            "updated".to_string()
        }
    } else {
        "error".to_string()
    };

    SkillUpdateReport {
        repo_root: repo_root.to_string(),
        skills,
        status,
        detail: combined,
        backup_ref,
    }
}

/// 一键安全更新全部干净且可快进的全局 Skill 仓库
pub async fn update_all_skills(cfg: &AppConfig, dry_run: bool) -> Vec<SkillUpdateReport> {
    let snapshots = scan_global_skills(cfg, !dry_run).await;
    let mut reports = Vec::new();
    for s in snapshots {
        if let Some(root) = s.repo_root {
            let skills = s.skill_names;
            if let Ok(rep) =
                tokio::task::spawn_blocking(move || update_skill_repo(&root, skills, dry_run)).await
            {
                reports.push(rep);
            }
        }
    }
    reports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_skill_statuses_accurately() {
        assert_eq!(classify_skill_status(false, 0, 0, 0, true).0, SkillStatus::LocalStatic);
        assert_eq!(classify_skill_status(true, 2, 0, 1, true).0, SkillStatus::SkippedDirty);
        assert_eq!(classify_skill_status(true, 0, 0, 0, false).0, SkillStatus::Attention);
        assert_eq!(classify_skill_status(true, 0, 1, 2, true).0, SkillStatus::Attention);
        assert_eq!(classify_skill_status(true, 0, 0, 3, true).0, SkillStatus::UpdateAvailable);
        assert_eq!(classify_skill_status(true, 0, 0, 0, true).0, SkillStatus::UpToDate);
    }

    #[test]
    fn finds_enclosing_git_root_for_nested_skill_dir() {
        let tmp = std::env::temp_dir().join("reposync_skill_test");
        let nested = tmp.join("skills").join("demo-skill");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join(".git")).unwrap();
        fs::create_dir_all(&nested).unwrap();

        let (found, _) = find_git_root(&nested);
        assert!(found.is_some());
        let found_clean = clean_display_path(&found.unwrap()).to_lowercase();
        let expected_clean = clean_display_path(&fs::canonicalize(&tmp).unwrap()).to_lowercase();
        assert_eq!(found_clean, expected_clean);

        let _ = fs::remove_dir_all(&tmp);
    }
}
