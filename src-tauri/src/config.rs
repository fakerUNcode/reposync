//! 跨平台应用配置持久化模块（Windows %APPDATA%\reposync / macOS ~/Library/Application Support/reposync）

use crate::models::{AppConfig, AutoCheckConfig};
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
        max_scan_depth: 3,
        ignored_repo_paths: Vec::new(),
        github_username: "fakerUNcode".to_string(),
        noreply_email: "162013739+fakerUNcode@users.noreply.github.com".to_string(),
        max_file_size_mb: 50,
        minimize_to_tray_on_close: true,
        auto_check: AutoCheckConfig::default(),
    }
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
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
