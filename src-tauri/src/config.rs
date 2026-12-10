//! 跨平台应用配置持久化模块（Windows %APPDATA%\reposync / macOS ~/Library/Application Support/reposync）

use crate::models::{default_skill_roots_vec, AppConfig, AutoCheckConfig};
use std::fs;
use std::path::PathBuf;

pub fn config_file_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("reposync").join("config.json")
}

/// 根据操作系统生成合理的默认工作区扫描路径与匿名提交身份
pub fn default_config() -> AppConfig {
    let mut roots = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if PathBuf::from(r"D:\workspace").exists() {
            roots.push(r"D:\workspace".to_string());
        } else if let Some(home) = dirs::home_dir() {
            roots.push(home.join("workspace").to_string_lossy().to_string());
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(home) = dirs::home_dir() {
            let ws = home.join("workspace");
            if ws.exists() {
                roots.push(ws.to_string_lossy().to_string());
            } else {
                roots.push(home.join("Documents").to_string_lossy().to_string());
            }
        }
    }

    AppConfig {
        workspace_roots: roots,
        skill_roots: default_skill_roots_vec(),
        max_scan_depth: 3,
        ignored_repo_paths: Vec::new(),
        github_username: "fakerUNcode".to_string(),
        noreply_email: "162013739+fakerUNcode@users.noreply.github.com".to_string(),
        max_file_size_mb: 50,
        minimize_to_tray_on_close: true,
        custom_git_path: String::new(),
        custom_gh_path: String::new(),
        auto_check: AutoCheckConfig::default(),
    }
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&content) {
            if cfg.skill_roots.is_empty() {
                cfg.skill_roots = default_skill_roots_vec();
            }
            return cfg;
        }
    }
    let cfg = default_config();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建配置目录: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("写入配置失败: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_legacy_config_without_skill_fields() {
        let legacy_json = r#"{
          "workspaceRoots": ["D:\\workspace"],
          "maxScanDepth": 3,
          "ignoredRepoPaths": [],
          "githubUsername": "fakerUNcode",
          "noreplyEmail": "162013739+fakerUNcode@users.noreply.github.com",
          "maxFileSizeMb": 50,
          "minimizeToTrayOnClose": true,
          "autoCheck": {
            "enabled": true,
            "scheduledEnabled": true,
            "scheduledTimes": ["09:00"],
            "intervalEnabled": true,
            "intervalMinutes": 30,
            "idleEnabled": true,
            "idleMaxCpuPercent": 25.0,
            "idleMinUserIdleMinutes": 5,
            "idleCooldownMinutes": 20,
            "notifyOnChanges": true,
            "autoFastForwardClean": false
          }
        }"#;
        let parsed: AppConfig = serde_json::from_str(legacy_json).expect("legacy config parses");
        assert!(!parsed.skill_roots.is_empty());
        assert!(parsed.auto_check.include_skills);
    }
}
