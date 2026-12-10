//! 跨平台 CLI 环境探测与 PATH 增强模块
//!
//! 彻底解决 macOS Finder/LaunchAgent 及 Windows 开机自启 GUI 进程中 PATH 残缺，
//! 导致无法启动 `gh`（如 /opt/homebrew/bin/gh 或 C:\Program Files\GitHub CLI\gh.exe）
//! 或 `git push` 无法回调 `gh auth git-credential` 的顽疾。

use crate::models::{AppConfig, CliEnvStatus};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

static CACHED_LOGIN_PATH: OnceLock<String> = OnceLock::new();
static CUSTOM_PATHS: OnceLock<Mutex<(String, String)>> = OnceLock::new();

fn custom_paths_lock() -> &'static Mutex<(String, String)> {
    CUSTOM_PATHS.get_or_init(|| Mutex::new((String::new(), String::new())))
}

/// 同步配置中的自定义 git / gh 路径（留空则自动探测）
pub fn sync_custom_cli_paths(cfg: &AppConfig) {
    if let Ok(mut guard) = custom_paths_lock().lock() {
        *guard = (
            cfg.custom_git_path.trim().to_string(),
            cfg.custom_gh_path.trim().to_string(),
        );
    }
}

pub fn get_custom_cli_paths() -> (String, String) {
    custom_paths_lock()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

/// 在 macOS/Linux 上尝试从登录 Shell 一次性获取用户真实 PATH（避免每次命令重复起 Shell）
#[cfg(unix)]
fn probe_unix_login_shell_path() -> Option<String> {
    for (shell, flag) in [("/bin/zsh", "-lc"), ("/bin/bash", "-lc")] {
        if !Path::new(shell).exists() {
            continue;
        }
        if let Ok(out) = Command::new(shell)
            .args([flag, "printf %s \"$PATH\""])
            .env("TERM", "dumb")
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() && s.contains('/') {
                    return Some(s);
                }
            }
        }
    }
    None
}

/// 构建去重后的跨平台增强 PATH（包含 Homebrew、GitHub CLI、Git、Scoop、Nix、Mise 等常见目录）
pub fn build_enriched_path() -> String {
    let base = CACHED_LOGIN_PATH.get_or_init(|| {
        let mut dirs_vec: Vec<String> = Vec::new();
        let current = std::env::var("PATH").unwrap_or_default();

        #[cfg(target_os = "macos")]
        {
            // macOS 优先注入 Homebrew (Apple Silicon & Intel) 与常见用户 CLI 目录
            dirs_vec.push("/opt/homebrew/bin".to_string());
            dirs_vec.push("/opt/homebrew/sbin".to_string());
            dirs_vec.push("/usr/local/bin".to_string());
            dirs_vec.push("/usr/local/sbin".to_string());
            dirs_vec.push("/opt/local/bin".to_string());
            if let Some(home) = dirs::home_dir() {
                dirs_vec.push(home.join(".local").join("bin").to_string_lossy().to_string());
                dirs_vec.push(home.join(".cargo").join("bin").to_string_lossy().to_string());
                dirs_vec.push(home.join(".nix-profile").join("bin").to_string_lossy().to_string());
                dirs_vec.push(
                    home.join(".local")
                        .join("share")
                        .join("mise")
                        .join("shims")
                        .to_string_lossy()
                        .to_string(),
                );
                dirs_vec.push(home.join(".asdf").join("shims").to_string_lossy().to_string());
            }
            if let Some(login_path) = probe_unix_login_shell_path() {
                for p in login_path.split(':') {
                    if !p.is_empty() {
                        dirs_vec.push(p.to_string());
                    }
                }
            }
            for p in current.split(':') {
                if !p.is_empty() {
                    dirs_vec.push(p.to_string());
                }
            }
            for sys_p in ["/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
                dirs_vec.push(sys_p.to_string());
            }
        }

        #[cfg(target_os = "windows")]
        {
            for p in current.split(';') {
                if !p.is_empty() {
                    dirs_vec.push(p.to_string());
                }
            }
            let candidates = [
                r"C:\Program Files\GitHub CLI",
                r"C:\Program Files (x86)\GitHub CLI",
                r"C:\Program Files\Git\cmd",
                r"C:\Program Files\Git\bin",
                r"C:\Program Files\Git\mingw64\bin",
                r"C:\Program Files (x86)\Git\cmd",
                r"D:\office-tools\dev tool\gh\bin",
            ];
            for c in candidates {
                dirs_vec.push(c.to_string());
            }
            if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
                dirs_vec.push(format!(r"{local_app}\Programs\GitHub CLI"));
                dirs_vec.push(format!(r"{local_app}\Programs\Git\cmd"));
                dirs_vec.push(format!(r"{local_app}\Microsoft\WinGet\Links"));
            }
            if let Some(home) = dirs::home_dir() {
                dirs_vec.push(home.join("scoop").join("shims").to_string_lossy().to_string());
            }
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Some(login_path) = probe_unix_login_shell_path() {
                for p in login_path.split(':') {
                    if !p.is_empty() {
                        dirs_vec.push(p.to_string());
                    }
                }
            }
            for p in current.split(':') {
                if !p.is_empty() {
                    dirs_vec.push(p.to_string());
                }
            }
            for sys_p in ["/usr/local/bin", "/usr/bin", "/bin"] {
                dirs_vec.push(sys_p.to_string());
            }
        }

        dedup_path_entries(&dirs_vec)
    });

    // 若用户配置了自定义 git/gh 路径，也把其所在父目录前置到 PATH
    let (custom_git, custom_gh) = get_custom_cli_paths();
    let mut extra_dirs = Vec::new();
    for raw in [custom_gh, custom_git] {
        if !raw.is_empty() {
            if let Some(parent) = Path::new(&raw).parent() {
                if !parent.as_os_str().is_empty() {
                    extra_dirs.push(parent.to_string_lossy().to_string());
                }
            }
        }
    }

    if extra_dirs.is_empty() {
        base.clone()
    } else {
        let sep = if cfg!(windows) { ';' } else { ':' };
        extra_dirs.extend(base.split(sep).map(|s| s.to_string()));
        dedup_path_entries(&extra_dirs)
    }
}

pub fn dedup_path_entries(entries: &[String]) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for item in entries {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = if cfg!(windows) {
            trimmed.to_lowercase()
        } else {
            trimmed.to_string()
        };
        if seen.insert(key) {
            unique.push(trimmed.to_string());
        }
    }
    unique.join(sep)
}

/// 在增强 PATH 与自定义路径中定位真实可执行文件路径
pub fn resolve_binary(bin_name: &str, custom_override: &str) -> PathBuf {
    let custom = custom_override.trim();
    if !custom.is_empty() && Path::new(custom).is_file() {
        return PathBuf::from(custom);
    }

    let enriched = build_enriched_path();
    let sep = if cfg!(windows) { ';' } else { ':' };

    #[cfg(windows)]
    let candidates: Vec<String> = if bin_name.to_lowercase().ends_with(".exe") {
        vec![bin_name.to_string()]
    } else {
        vec![format!("{bin_name}.exe"), format!("{bin_name}.cmd"), bin_name.to_string()]
    };

    #[cfg(not(windows))]
    let candidates: Vec<String> = vec![bin_name.to_string()];

    for dir in enriched.split(sep) {
        if dir.is_empty() {
            continue;
        }
        let base = Path::new(dir);
        for cand in &candidates {
            let full = base.join(cand);
            if full.is_file() {
                return full;
            }
        }
    }

    PathBuf::from(bin_name)
}

/// 构造已注入增强 PATH 与非交互参数的 `git` Command
pub fn new_git_command() -> Command {
    let (custom_git, _) = get_custom_cli_paths();
    let git_bin = resolve_binary("git", &custom_git);
    let mut cmd = Command::new(git_bin);
    cmd.env("PATH", build_enriched_path())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_HTTP_LOW_SPEED_LIMIT", "1000")
        .env("GIT_HTTP_LOW_SPEED_TIME", "25")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o ConnectTimeout=10")
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1");

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd
}

/// 构造已注入增强 PATH、禁分页器与禁色彩转义的 `gh` Command
pub fn new_gh_command() -> Command {
    let (_, custom_gh) = get_custom_cli_paths();
    let gh_bin = resolve_binary("gh", &custom_gh);
    let mut cmd = Command::new(gh_bin);
    cmd.env("PATH", build_enriched_path())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_PAGER", "")
        .env("PAGER", "")
        .env("NO_COLOR", "1")
        .env("CLICOLOR", "0");

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd
}

/// 从 `gh auth status` 输出中提取当前登录账号名
pub fn parse_gh_auth_account(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        // 常见格式: "✓ Logged in to github.com account fakerUNcode (keyring)"
        if let Some(idx) = trimmed.find("account ") {
            let rest = &trimmed[idx + "account ".len()..];
            if let Some(acct) = rest.split_whitespace().next() {
                let clean = acct.trim_matches(|c| c == '(' || c == ')' || c == ',');
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
        // 旧版格式: "Logged in to github.com as fakerUNcode"
        if let Some(idx) = trimmed.find(" as ") {
            let rest = &trimmed[idx + " as ".len()..];
            if let Some(acct) = rest.split_whitespace().next() {
                let clean = acct.trim_matches(|c| c == '(' || c == ')' || c == ',');
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

/// 实时诊断本机 git 与 gh CLI 的可用性、实际路径及登录态
pub fn check_cli_environment(cfg: &AppConfig) -> CliEnvStatus {
    sync_custom_cli_paths(cfg);
    let (custom_git, custom_gh) = get_custom_cli_paths();

    let git_path = resolve_binary("git", &custom_git);
    let (git_ok, git_version) = match new_git_command().arg("--version").output() {
        Ok(o) if o.status.success() => (
            true,
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string(),
        ),
        Ok(o) => (false, String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => (false, format!("未找到 git: {e}")),
    };

    let gh_path = resolve_binary("gh", &custom_gh);
    let (gh_ok, gh_version) = match new_gh_command().arg("--version").output() {
        Ok(o) if o.status.success() => (
            true,
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string(),
        ),
        Ok(o) => (false, String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => (false, format!("未找到 gh: {e}")),
    };

    let (gh_authenticated, gh_account, gh_auth_detail) = if gh_ok {
        match new_gh_command().args(["auth", "status"]).output() {
            Ok(o) => {
                let combined = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                );
                let acct = parse_gh_auth_account(&combined);
                if o.status.success() {
                    (
                        true,
                        acct.clone(),
                        format!(
                            "已登录 GitHub 账号 {}",
                            acct.unwrap_or_else(|| "(已认证)".to_string())
                        ),
                    )
                } else {
                    (
                        false,
                        None,
                        "gh 已安装但尚未登录，请在终端执行 `gh auth login` 完成认证。".to_string(),
                    )
                }
            }
            Err(e) => (false, None, format!("检查 gh 登录状态失败: {e}")),
        }
    } else {
        (
            false,
            None,
            if cfg!(target_os = "macos") {
                "未检测到 gh CLI：请在 macOS 终端运行 `brew install gh && gh auth login`，或在下方指定 gh 可执行路径（通常为 /opt/homebrew/bin/gh）。".to_string()
            } else {
                "未检测到 gh CLI：请安装 GitHub CLI 并运行 `gh auth login`，或在下方指定 gh.exe 路径。".to_string()
            },
        )
    };

    CliEnvStatus {
        git_ok,
        git_path: git_path.to_string_lossy().to_string(),
        git_version,
        gh_ok,
        gh_path: gh_path.to_string_lossy().to_string(),
        gh_version,
        gh_authenticated,
        gh_account,
        gh_auth_detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_path_preserving_order() {
        let input = vec![
            "/opt/homebrew/bin".to_string(),
            "/usr/local/bin".to_string(),
            "/opt/homebrew/bin".to_string(),
            "".to_string(),
        ];
        let joined = dedup_path_entries(&input);
        let sep = if cfg!(windows) { ';' } else { ':' };
        let parts: Vec<&str> = joined.split(sep).collect();
        assert_eq!(parts, vec!["/opt/homebrew/bin", "/usr/local/bin"]);
    }

    #[test]
    fn parses_gh_auth_account_for_modern_and_legacy_formats() {
        let modern = "github.com\n  ✓ Logged in to github.com account fakerUNcode (keyring)\n";
        assert_eq!(parse_gh_auth_account(modern).as_deref(), Some("fakerUNcode"));
        let legacy = "  ✓ Logged in to github.com as StarlightSoar (oauth_token)\n";
        assert_eq!(parse_gh_auth_account(legacy).as_deref(), Some("StarlightSoar"));
    }
}
