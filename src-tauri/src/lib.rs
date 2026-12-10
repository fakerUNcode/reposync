//! RepoSync Tauri 2 应用装配与全部前后端 IPC Command 入口

mod cli_env;
mod config;
mod git_engine;
mod guardrails;
mod models;
mod scheduler;
mod skill_manager;

use crate::config::{load_config, save_config};
use crate::models::{
    ActionResult, AppConfig, BackupRef, CliEnvStatus, CommitEntry, RepoHealth, RepoSnapshot,
    SkillSnapshot, SkillUpdateReport, StashEntry, SyncPlanItem, SystemMetrics,
};
use crate::scheduler::{collect_system_metrics, spawn_background_scheduler, SchedulerRuntime};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

pub struct SharedState {
    pub config: Arc<Mutex<AppConfig>>,
    pub scheduler_rt: Arc<Mutex<SchedulerRuntime>>,
}

#[tauri::command]
fn get_config(state: State<'_, SharedState>) -> AppConfig {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
fn update_config(state: State<'_, SharedState>, new_config: AppConfig) -> Result<AppConfig, String> {
    save_config(&new_config)?;
    cli_env::sync_custom_cli_paths(&new_config);
    let mut cfg = state.config.lock().unwrap();
    *cfg = new_config.clone();
    Ok(new_config)
}

#[tauri::command]
async fn check_cli_environment(state: State<'_, SharedState>) -> Result<CliEnvStatus, String> {
    let cfg = state.config.lock().unwrap().clone();
    tokio::task::spawn_blocking(move || cli_env::check_cli_environment(&cfg))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| format!("读取开机自启动状态失败: {e}"))
}

#[tauri::command]
fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable()
            .map_err(|e| format!("开启开机自启动失败: {e}"))?;
    } else {
        mgr.disable()
            .map_err(|e| format!("取消开机自启动失败: {e}"))?;
    }
    mgr.is_enabled()
        .map_err(|e| format!("校验开机自启动状态失败: {e}"))
}

#[tauri::command]
async fn scan_all_repos(
    state: State<'_, SharedState>,
    do_fetch: bool,
) -> Result<Vec<RepoSnapshot>, String> {
    let cfg = state.config.lock().unwrap().clone();
    Ok(git_engine::scan_workspace(&cfg, do_fetch).await)
}

#[tauri::command]
async fn inspect_single_repo(
    state: State<'_, SharedState>,
    repo_path: String,
    do_fetch: bool,
) -> Result<RepoSnapshot, String> {
    let cfg = state.config.lock().unwrap().clone();
    tokio::task::spawn_blocking(move || git_engine::inspect_repo(Path::new(&repo_path), &cfg, do_fetch))
        .await
        .map_err(|e| format!("任务执行中断: {e}"))
}

#[tauri::command]
async fn git_fetch(repo_path: String) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::fetch_repo(Path::new(&repo_path)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_pull_ff(repo_path: String) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::pull_ff_only(Path::new(&repo_path)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_align_pre_commit(repo_path: String, sync_remote: bool) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::align_pre_commit(Path::new(&repo_path), sync_remote))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_commit(
    state: State<'_, SharedState>,
    repo_path: String,
    commit_message: String,
    selected_files: Option<Vec<String>>,
) -> Result<ActionResult, String> {
    let cfg = state.config.lock().unwrap().clone();
    tokio::task::spawn_blocking(move || {
        git_engine::stage_and_commit(Path::new(&repo_path), &cfg, &commit_message, selected_files)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_push_pre_commit(
    state: State<'_, SharedState>,
    repo_path: String,
) -> Result<ActionResult, String> {
    let cfg = state.config.lock().unwrap().clone();
    tokio::task::spawn_blocking(move || git_engine::push_pre_commit(Path::new(&repo_path), &cfg))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_create_pr(repo_path: String, title: String, body: String) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::create_pr(Path::new(&repo_path), &title, &body))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_merge_pr_squash(repo_path: String, subject: String) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::merge_pr_squash(Path::new(&repo_path), &subject))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_governed_push_merge(
    state: State<'_, SharedState>,
    repo_path: String,
    commit_message: String,
    selected_files: Option<Vec<String>>,
) -> Result<ActionResult, String> {
    let cfg = state.config.lock().unwrap().clone();
    tokio::task::spawn_blocking(move || {
        git_engine::governed_push_and_merge(
            Path::new(&repo_path),
            &cfg,
            &commit_message,
            selected_files,
        )
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_checkout(
    repo_path: String,
    branch: String,
    create_new: bool,
) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || {
        git_engine::checkout_branch(Path::new(&repo_path), &branch, create_new)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_stash_push(repo_path: String, message: String) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::stash_push(Path::new(&repo_path), &message))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_stash_pop(repo_path: String, index: usize) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::stash_pop(Path::new(&repo_path), index))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_stash_drop(repo_path: String, index: usize) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || git_engine::stash_drop(Path::new(&repo_path), index))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_list_stashes(repo_path: String) -> Result<Vec<StashEntry>, String> {
    tokio::task::spawn_blocking(move || git_engine::list_stashes(Path::new(&repo_path)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_commit_log(repo_path: String, limit: usize) -> Result<Vec<CommitEntry>, String> {
    tokio::task::spawn_blocking(move || git_engine::get_commit_log(Path::new(&repo_path), limit))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_diff(repo_path: String, file_path: Option<String>) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        git_engine::get_repo_diff(Path::new(&repo_path), file_path.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_list_backups(repo_path: String) -> Result<Vec<BackupRef>, String> {
    tokio::task::spawn_blocking(move || git_engine::list_backups(Path::new(&repo_path)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_rollback_backup(repo_path: String, ref_name: String) -> Result<ActionResult, String> {
    tokio::task::spawn_blocking(move || {
        git_engine::rollback_to_backup(Path::new(&repo_path), &ref_name)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_install_guardrails(
    state: State<'_, SharedState>,
    repo_path: String,
) -> Result<ActionResult, String> {
    let cfg = state.config.lock().unwrap().clone();
    tokio::task::spawn_blocking(move || git_engine::setup_repo_guardrails(Path::new(&repo_path), &cfg))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn plan_sync_mode(
    state: State<'_, SharedState>,
    mode: String,
) -> Result<Vec<SyncPlanItem>, String> {
    let cfg = state.config.lock().unwrap().clone();
    let snaps = git_engine::scan_workspace(&cfg, true).await;
    let mut items = if mode == "leave" {
        git_engine::build_leave_plan(&snaps)
    } else if mode == "smart" {
        git_engine::build_smart_plan(&snaps)
    } else {
        git_engine::build_arrive_plan(&snaps)
    };

    // 傻瓜式一键智能同步模式同时纳入有上游更新的干净全局 Skill
    if mode == "smart" {
        let skills = skill_manager::scan_global_skills(&cfg, true).await;
        for sk in skills {
            if sk.status == crate::models::SkillStatus::UpdateAvailable {
                if let Some(root) = sk.repo_root {
                    items.push(SyncPlanItem {
                        repo_name: format!("Skill: {}", sk.skill_names.join(" + ")),
                        repo_path: root,
                        health: RepoHealth::FastForwardable,
                        planned_action: format!("安全快进 Skill (+{} 提交)", sk.behind),
                        category: "skill".to_string(),
                        safe: true,
                        reason: sk.status_detail,
                        suggested_commit_message: None,
                    });
                }
            }
        }
    }
    Ok(items)
}

#[tauri::command]
async fn execute_arrive_batch(state: State<'_, SharedState>) -> Result<Vec<ActionResult>, String> {
    let cfg = state.config.lock().unwrap().clone();
    let snaps = git_engine::scan_workspace(&cfg, false).await;
    let mut results = Vec::new();
    for s in snaps {
        let p = Path::new(&s.path).to_path_buf();
        match s.health {
            RepoHealth::FastForwardable => {
                if let Ok(r) = tokio::task::spawn_blocking(move || git_engine::pull_ff_only(&p)).await {
                    results.push(r);
                }
            }
            RepoHealth::SquashDiverged => {
                let sync_remote = s.guardrails.is_owned_remote;
                if let Ok(r) =
                    tokio::task::spawn_blocking(move || git_engine::align_pre_commit(&p, sync_remote))
                        .await
                {
                    results.push(r);
                }
            }
            _ => {}
        }
    }
    Ok(results)
}

#[tauri::command]
async fn scan_global_skills(
    state: State<'_, SharedState>,
    do_fetch: bool,
) -> Result<Vec<SkillSnapshot>, String> {
    let cfg = state.config.lock().unwrap().clone();
    Ok(skill_manager::scan_global_skills(&cfg, do_fetch).await)
}

#[tauri::command]
async fn update_single_skill(
    repo_root: String,
    skills: Vec<String>,
    dry_run: bool,
    linked_workspace_repo: Option<String>,
) -> Result<SkillUpdateReport, String> {
    tokio::task::spawn_blocking(move || {
        skill_manager::update_skill_repo(&repo_root, skills, dry_run, linked_workspace_repo)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_all_skills(
    state: State<'_, SharedState>,
    dry_run: bool,
) -> Result<Vec<SkillUpdateReport>, String> {
    let cfg = state.config.lock().unwrap().clone();
    Ok(skill_manager::update_all_skills(&cfg, dry_run).await)
}

#[tauri::command]
fn get_system_metrics(state: State<'_, SharedState>) -> SystemMetrics {
    let cfg = state.config.lock().unwrap().clone();
    collect_system_metrics(&cfg, &state.scheduler_rt)
}

#[tauri::command]
fn open_repo_folder(repo_path: String) -> Result<(), String> {
    git_engine::open_in_file_manager(Path::new(&repo_path))
}

#[tauri::command]
fn open_repo_terminal(repo_path: String) -> Result<(), String> {
    git_engine::open_in_terminal(Path::new(&repo_path))
}

#[tauri::command]
fn open_repo_github(remote_url: String) -> Result<(), String> {
    git_engine::open_on_github(&remote_url)
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let loaded = load_config();
    cli_env::sync_custom_cli_paths(&loaded);
    let initial_cfg = Arc::new(Mutex::new(loaded));
    let scheduler_rt = Arc::new(Mutex::new(SchedulerRuntime::default()));

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(SharedState {
            config: Arc::clone(&initial_cfg),
            scheduler_rt: Arc::clone(&scheduler_rt),
        })
        .setup(move |app| {
            let handle = app.handle().clone();

            // 构建原生系统托盘菜单（Windows 托盘 / macOS 菜单栏）
            let autostart_checked = handle.autolaunch().is_enabled().unwrap_or(false);
            let show_item = MenuItem::with_id(&handle, "show", "打开 RepoSync 主界面", true, None::<&str>)?;
            let smart_sync = MenuItem::with_id(&handle, "smart_sync", "一键智能同步全部", true, None::<&str>)?;
            let check_now = MenuItem::with_id(&handle, "check_now", "一键检查全部仓库", true, None::<&str>)?;
            let check_skills = MenuItem::with_id(&handle, "check_skills", "检查全局 Skill 更新", true, None::<&str>)?;
            let arrive_sync = MenuItem::with_id(&handle, "arrive_sync", "切机到达 一键快进同步", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(&handle)?;
            let autostart_item = CheckMenuItem::with_id(
                &handle,
                "toggle_autostart",
                "开机自动启动",
                true,
                autostart_checked,
                None::<&str>,
            )?;
            let sep2 = PredefinedMenuItem::separator(&handle)?;
            let quit_item = MenuItem::with_id(&handle, "quit", "退出 RepoSync", true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                &handle,
                &[
                    &show_item,
                    &smart_sync,
                    &check_now,
                    &check_skills,
                    &arrive_sync,
                    &sep1,
                    &autostart_item,
                    &sep2,
                    &quit_item,
                ],
            )?;

            let autostart_menu_clone = autostart_item.clone();
            let mut tray_builder = TrayIconBuilder::with_id("reposync-tray")
                .tooltip("RepoSync — 双机 Git 同步中枢")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app_h, event| match event.id.as_ref() {
                    "show" => show_main_window(app_h),
                    "smart_sync" => {
                        show_main_window(app_h);
                        let _ = app_h.emit("reposync://tray-action", "smart_sync");
                    }
                    "check_now" => {
                        show_main_window(app_h);
                        let _ = app_h.emit("reposync://tray-action", "scan_all");
                    }
                    "check_skills" => {
                        show_main_window(app_h);
                        let _ = app_h.emit("reposync://tray-action", "scan_skills");
                    }
                    "arrive_sync" => {
                        show_main_window(app_h);
                        let _ = app_h.emit("reposync://tray-action", "arrive_sync");
                    }
                    "toggle_autostart" => {
                        let mgr = app_h.autolaunch();
                        let currently = mgr.is_enabled().unwrap_or(false);
                        let _ = if currently { mgr.disable() } else { mgr.enable() };
                        let next = mgr.is_enabled().unwrap_or(!currently);
                        let _ = autostart_menu_clone.set_checked(next);
                        let _ = app_h.emit("reposync://autostart-changed", next);
                    }
                    "quit" => {
                        app_h.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            // 若以 --minimized 自启，保持托盘静默常驻不抢占焦点
            if std::env::args().any(|a| a == "--minimized") {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            // 启动后台三模式自动检查调度器
            spawn_background_scheduler(handle, Arc::clone(&initial_cfg), Arc::clone(&scheduler_rt));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<SharedState>();
                let minimize = state.config.lock().unwrap().minimize_to_tray_on_close;
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            update_config,
            check_cli_environment,
            get_autostart_enabled,
            set_autostart_enabled,
            scan_all_repos,
            inspect_single_repo,
            git_fetch,
            git_pull_ff,
            git_align_pre_commit,
            git_commit,
            git_push_pre_commit,
            git_create_pr,
            git_merge_pr_squash,
            git_governed_push_merge,
            git_checkout,
            git_stash_push,
            git_stash_pop,
            git_stash_drop,
            git_list_stashes,
            git_commit_log,
            git_diff,
            git_list_backups,
            git_rollback_backup,
            git_install_guardrails,
            plan_sync_mode,
            execute_arrive_batch,
            scan_global_skills,
            update_single_skill,
            update_all_skills,
            get_system_metrics,
            open_repo_folder,
            open_repo_terminal,
            open_repo_github,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RepoSync Tauri application");
}
