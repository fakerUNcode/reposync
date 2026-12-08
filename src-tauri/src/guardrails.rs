//! tech-orator 安全门禁与 Git 治理钩子模块
//! 负责在推送前拦截敏感凭证、超大文件、非匿名邮箱以及第三方只读上游误推，
//! 并支持跨平台一键安装 pre-commit / pre-push 治理钩子。

use crate::models::{DirtyFile, GuardrailIssue, GuardrailReport};
use std::fs;
use std::path::Path;

/// 判断路径是否命中敏感凭证黑名单（与 tech-orator engineering_and_git_guardrails.md 保持一致）
pub fn is_secret_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/").to_lowercase();
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);

    file_name == ".env"
        || file_name.starts_with(".env.")
        || file_name.ends_with(".pem")
        || file_name.ends_with(".key")
        || file_name.ends_with(".p12")
        || file_name.ends_with(".pfx")
        || file_name.contains("id_rsa")
        || file_name.contains("id_ed25519")
        || file_name.ends_with("settings.local.json")
}

/// 判断邮箱是否符合 GitHub 匿名邮箱规范 (*@users.noreply.github.com)
pub fn is_valid_noreply_email(email: &str) -> bool {
    let trimmed = email.trim().to_lowercase();
    trimmed.ends_with("@users.noreply.github.com") && trimmed.len() > "@users.noreply.github.com".len()
}

/// 从 GitHub HTTPS 或 SSH 远程 URL 中解析仓库 Owner
pub fn extract_github_owner(remote_url: &str) -> Option<String> {
    let url = remote_url.trim();
    if let Some(rest) = url.strip_prefix("https://github.com/") {
        return rest.split('/').next().map(|s| s.to_string());
    }
    if let Some(rest) = url.strip_prefix("http://github.com/") {
        return rest.split('/').next().map(|s| s.to_string());
    }
    if let Some(rest) = url.strip_prefix("git@github.com:") {
        return rest.split('/').next().map(|s| s.to_string());
    }
    if let Some(rest) = url.strip_prefix("ssh://git@github.com/") {
        return rest.split('/').next().map(|s| s.to_string());
    }
    None
}

/// 对仓库进行全面安全门禁体检
pub fn evaluate_guardrails(
    repo_path: &Path,
    configured_email: &str,
    remote_url: Option<&str>,
    owned_github_user: &str,
    dirty_files: &[DirtyFile],
    max_file_size_mb: u64,
) -> GuardrailReport {
    let mut issues = Vec::new();

    let hooks_dir = repo_path.join(".git").join("hooks");
    let has_pre_commit_hook = hooks_dir.join("pre-commit").exists();
    let has_pre_push_hook = hooks_dir.join("pre-push").exists();

    let email_valid = is_valid_noreply_email(configured_email);
    if !email_valid {
        issues.push(GuardrailIssue {
            code: "NON_NOREPLY_EMAIL".to_string(),
            severity: "block".to_string(),
            title: "未配置 GitHub 匿名邮箱".to_string(),
            detail: format!(
                "当前邮箱 '{}' 不符合 *@users.noreply.github.com 规范，点击“安装治理钩子”可一键修正。",
                if configured_email.is_empty() { "(未设置)" } else { configured_email }
            ),
            path: None,
        });
    }

    if !has_pre_commit_hook || !has_pre_push_hook {
        issues.push(GuardrailIssue {
            code: "MISSING_HOOKS".to_string(),
            severity: "warn".to_string(),
            title: "缺少本地 Git 治理钩子".to_string(),
            detail: format!(
                "pre-commit: {} / pre-push: {}（建议一键安装以防直推 main）",
                if has_pre_commit_hook { "已装" } else { "缺失" },
                if has_pre_push_hook { "已装" } else { "缺失" }
            ),
            path: None,
        });
    }

    let remote_owner = remote_url.and_then(extract_github_owner);
    let is_owned_remote = match (&remote_owner, owned_github_user.is_empty()) {
        (Some(owner), false) => owner.eq_ignore_ascii_case(owned_github_user),
        (None, _) => false,
        _ => true,
    };

    let max_bytes = max_file_size_mb * 1024 * 1024;
    for f in dirty_files {
        if is_secret_path(&f.path) {
            issues.push(GuardrailIssue {
                code: "SECRET_FILE".to_string(),
                severity: "block".to_string(),
                title: "拦截到敏感凭证/私钥文件".to_string(),
                detail: format!("禁止提交敏感文件: {}", f.path),
                path: Some(f.path.clone()),
            });
        }
        if f.size_bytes > max_bytes {
            let mb = f.size_bytes as f64 / (1024.0 * 1024.0);
            issues.push(GuardrailIssue {
                code: "LARGE_FILE".to_string(),
                severity: "block".to_string(),
                title: format!("超大文件超过 {} MB 阈值", max_file_size_mb),
                detail: format!("{} ({:.1} MB) 可能导致 GitHub 推送失败或仓库膨胀，请加入 .gitignore。", f.path, mb),
                path: Some(f.path.clone()),
            });
        }
    }

    let passed = !issues.iter().any(|i| i.severity == "block");

    GuardrailReport {
        passed,
        has_pre_commit_hook,
        has_pre_push_hook,
        email_valid,
        configured_email: configured_email.to_string(),
        is_owned_remote,
        remote_owner,
        issues,
    }
}

/// 跨平台一键安装 pre-commit（匿名邮箱 + 敏感文件拦截）与 pre-push（禁止直推 main）钩子
pub fn install_hooks(repo_path: &Path) -> Result<Vec<String>, String> {
    let hooks_dir = repo_path.join(".git").join("hooks");
    if !hooks_dir.exists() {
        return Err("目标目录不是有效的 Git 仓库（缺少 .git/hooks）".to_string());
    }

    let pre_commit_script = r#"#!/bin/sh
# Installed by RepoSync (tech-orator Git Governance)
email=$(git config user.email)
case "$email" in
  *@users.noreply.github.com) ;;
  *)
    echo "[RepoSync Guardrail] Blocked commit: user.email ('$email') must match *@users.noreply.github.com" >&2
    exit 1
    ;;
esac

staged=$(git diff --cached --name-only)
for f in $staged; do
  lower=$(echo "$f" | tr '[:upper:]' '[:lower:]')
  base=$(basename "$lower")
  case "$base" in
    .env|.env.*|*.pem|*.key|*.p12|*.pfx|*id_rsa*|*id_ed25519*|*settings.local.json)
      echo "[RepoSync Guardrail] Blocked commit: secret file '$f' detected." >&2
      exit 1
      ;;
  esac
done
exit 0
"#;

    let pre_push_script = r#"#!/bin/sh
# Installed by RepoSync (tech-orator Git Governance)
while read local_ref local_sha remote_ref remote_sha; do
  if [ "$remote_ref" = "refs/heads/main" ] || [ "$local_ref" = "refs/heads/main" ]; then
    echo "[RepoSync Guardrail] Blocked direct push to main. Commit on pre-commit and merge via GitHub PR (Squash & Merge)." >&2
    exit 1
  fi
done
exit 0
"#;

    let pre_commit_path = hooks_dir.join("pre-commit");
    let pre_push_path = hooks_dir.join("pre-push");

    fs::write(&pre_commit_path, pre_commit_script)
        .map_err(|e| format!("写入 pre-commit 钩子失败: {e}"))?;
    fs::write(&pre_push_path, pre_push_script)
        .map_err(|e| format!("写入 pre-push 钩子失败: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for p in [&pre_commit_path, &pre_push_path] {
            let mut perms = fs::metadata(p).map_err(|e| e.to_string())?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(p, perms).map_err(|e| e.to_string())?;
        }
    }

    Ok(vec![
        format!("已安装 {}", pre_commit_path.display()),
        format!("已安装 {}", pre_push_path.display()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_secret_files_accurately() {
        assert!(is_secret_path(".env"));
        assert!(is_secret_path("config/.env.production"));
        assert!(is_secret_path("keys/server.pem"));
        assert!(is_secret_path("certs/private.key"));
        assert!(is_secret_path(".ssh/id_ed25519"));
        assert!(is_secret_path(".claude/settings.local.json"));
        assert!(!is_secret_path("src/main.rs"));
        assert!(!is_secret_path("docs/environment_guide.md"));
    }

    #[test]
    fn validates_noreply_email() {
        assert!(is_valid_noreply_email("162013739+fakerUNcode@users.noreply.github.com"));
        assert!(!is_valid_noreply_email("realuser@gmail.com"));
        assert!(!is_valid_noreply_email(""));
    }

    #[test]
    fn extracts_github_owner_from_https_and_ssh() {
        assert_eq!(
            extract_github_owner("https://github.com/fakerUNcode/lw.git").as_deref(),
            Some("fakerUNcode")
        );
        assert_eq!(
            extract_github_owner("git@github.com:Mercury-02/UCAS_course_tools.git").as_deref(),
            Some("Mercury-02")
        );
        assert_eq!(extract_github_owner("https://gitlab.com/foo/bar.git"), None);
    }
}
