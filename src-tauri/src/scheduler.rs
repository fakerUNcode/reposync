//! 三模式后台自动检查调度器
//!
//! 同时支持用户自由开关与组合的三种自动触发策略：
//! 1. 定时检查（每日指定 HH:MM 时间点，当天去重）
//! 2. 隔段时间自动检查（固定分钟间隔）
//! 3. 电脑资源闲时自动检查（CPU 占用低于阈值 + 键鼠无输入空闲超时 + 冷却防抖）

use crate::git_engine::{pull_ff_only, scan_workspace};
use crate::models::{AppConfig, AutoCheckEvent, RepoHealth, SkillStatus, SystemMetrics};
use crate::skill_manager::scan_global_skills;
use chrono::{DateTime, Local};
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use sysinfo::System;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

pub struct SchedulerRuntime {
    pub last_auto_check_at: Option<DateTime<Local>>,
    pub last_auto_check_trigger: Option<String>,
    pub fired_schedule_keys: HashSet<String>,
    pub last_cpu_usage: f32,
}

impl Default for SchedulerRuntime {
    fn default() -> Self {
        Self {
            last_auto_check_at: None,
            last_auto_check_trigger: None,
            fired_schedule_keys: HashSet::new(),
            last_cpu_usage: 0.0,
        }
    }
}

/// 跨平台获取用户键鼠空闲秒数（Windows: GetLastInputInfo / macOS: CoreGraphics）
pub fn get_user_idle_seconds() -> u64 {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        let ok = unsafe { GetLastInputInfo(&mut info) };
        if ok != 0 {
            let now_ms = unsafe { GetTickCount64() };
            let last_ms = info.dwTime as u64;
            // 处理 32 位 dwTime 环绕
            let now32 = (now_ms & 0xFFFF_FFFF) as u32;
            let diff_ms = now32.wrapping_sub(info.dwTime) as u64;
            let _ = last_ms;
            return diff_ms / 1000;
        }
        0
    }

    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
        }
        // kCGEventSourceStateCombinedSessionState = 0, kCGAnyInputEventType = u32::MAX
        let secs = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
        if secs.is_finite() && secs >= 0.0 {
            secs as u64
        } else {
            0
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        0
    }
}

/// 采样当前系统 CPU 与键鼠空闲指标，供前端实时展示“资源闲时检查”状态
pub fn collect_system_metrics(cfg: &AppConfig, rt: &Arc<Mutex<SchedulerRuntime>>) -> SystemMetrics {
    let mut sys = System::new();
    sys.refresh_cpu_usage();
    std::thread::sleep(std::time::Duration::from_millis(120));
    sys.refresh_cpu_usage();
    let cpu = sys.global_cpu_usage();
    let idle_secs = get_user_idle_seconds();

    let is_idle = cpu <= cfg.auto_check.idle_max_cpu_percent
        && idle_secs >= cfg.auto_check.idle_min_user_idle_minutes * 60;

    let mut guard = rt.lock().unwrap();
    guard.last_cpu_usage = cpu;

    SystemMetrics {
        cpu_usage_percent: (cpu * 10.0).round() / 10.0,
        user_idle_seconds: idle_secs,
        is_system_idle_for_sync: is_idle,
        last_auto_check_at: guard
            .last_auto_check_at
            .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()),
        last_auto_check_trigger: guard.last_auto_check_trigger.clone(),
        platform: std::env::consts::OS.to_string(),
    }
}

/// 纯函数：判断当前时刻是否满足三种自动检查触发条件之一
pub fn evaluate_trigger(
    cfg: &AppConfig,
    now: DateTime<Local>,
    last_check: Option<DateTime<Local>>,
    fired_keys: &HashSet<String>,
    cpu_percent: f32,
    user_idle_secs: u64,
) -> Option<(String, Option<String>)> {
    if !cfg.auto_check.enabled {
        return None;
    }

    // 1. 定时检查（HH:MM）
    if cfg.auto_check.scheduled_enabled {
        let hhmm = now.format("%H:%M").to_string();
        let day_key = format!("{}@{}", now.format("%Y-%m-%d"), hhmm);
        if cfg.auto_check.scheduled_times.iter().any(|t| t.trim() == hhmm)
            && !fired_keys.contains(&day_key)
        {
            return Some((format!("定时检查 ({hhmm})"), Some(day_key)));
        }
    }

    let elapsed_mins = last_check
        .map(|prev| now.signed_duration_since(prev).num_minutes().max(0) as u64)
        .unwrap_or(u64::MAX);

    // 2. 固定间隔自动检查
    if cfg.auto_check.interval_enabled
        && cfg.auto_check.interval_minutes > 0
        && elapsed_mins >= cfg.auto_check.interval_minutes
    {
        return Some((
            format!("间隔自动检查 (每 {} 分钟)", cfg.auto_check.interval_minutes),
            None,
        ));
    }

    // 3. 电脑资源闲时自动检查
    if cfg.auto_check.idle_enabled
        && cpu_percent <= cfg.auto_check.idle_max_cpu_percent
        && user_idle_secs >= cfg.auto_check.idle_min_user_idle_minutes * 60
        && elapsed_mins >= cfg.auto_check.idle_cooldown_minutes
    {
        return Some((
            format!(
                "资源闲时检查 (CPU {:.0}% / 空闲 {} 分钟)",
                cpu_percent,
                user_idle_secs / 60
            ),
            None,
        ));
    }

    None
}

/// 启动后台常驻 Tokio 调度任务（每 30 秒低开销轮询一次条件）
pub fn spawn_background_scheduler(
    app: AppHandle,
    config_state: Arc<Mutex<AppConfig>>,
    runtime_state: Arc<Mutex<SchedulerRuntime>>,
) {
    tauri::async_runtime::spawn(async move {
        let mut sys = System::new();
        // 启动后等待 15 秒再进入常规检测，避免拖慢冷启动
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;

        loop {
            sys.refresh_cpu_usage();
            let cpu = sys.global_cpu_usage();
            let idle_secs = get_user_idle_seconds();
            let now = Local::now();

            let cfg_snapshot = config_state.lock().unwrap().clone();
            let trigger_decision = {
                let mut rt = runtime_state.lock().unwrap();
                rt.last_cpu_usage = cpu;
                // 清理非当日的定时去重 key
                let today_prefix = now.format("%Y-%m-%d").to_string();
                rt.fired_schedule_keys.retain(|k| k.starts_with(&today_prefix));
                evaluate_trigger(
                    &cfg_snapshot,
                    now,
                    rt.last_auto_check_at,
                    &rt.fired_schedule_keys,
                    cpu,
                    idle_secs,
                )
            };

            if let Some((trigger_label, schedule_key)) = trigger_decision {
                let mut snapshots = scan_workspace(&cfg_snapshot, true).await;
                let skills = if cfg_snapshot.auto_check.include_skills {
                    scan_global_skills(&cfg_snapshot, true).await
                } else {
                    Vec::new()
                };
                let skill_updates_count = skills
                    .iter()
                    .filter(|s| s.status == SkillStatus::UpdateAvailable)
                    .count();

                // 可选：用户显式开启“自动快进干净仓库”时，对安全可快进仓库自动执行 ff-only
                if cfg_snapshot.auto_check.auto_fast_forward_clean {
                    let mut synced_any = false;
                    for s in &snapshots {
                        if s.health == RepoHealth::FastForwardable && s.dirty_files.is_empty() {
                            let res = pull_ff_only(Path::new(&s.path));
                            if res.ok {
                                synced_any = true;
                            }
                        }
                    }
                    if synced_any {
                        snapshots = scan_workspace(&cfg_snapshot, false).await;
                    }
                }

                let need_pull = snapshots
                    .iter()
                    .filter(|s| matches!(s.health, RepoHealth::FastForwardable | RepoHealth::SquashDiverged))
                    .count();
                let need_push = snapshots
                    .iter()
                    .filter(|s| matches!(s.health, RepoHealth::LocalDirty | RepoHealth::LocalAhead))
                    .count();
                let conflicts = snapshots
                    .iter()
                    .filter(|s| matches!(s.health, RepoHealth::BothChanged | RepoHealth::GuardrailBlocked))
                    .count();

                let checked_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                {
                    let mut rt = runtime_state.lock().unwrap();
                    rt.last_auto_check_at = Some(Local::now());
                    rt.last_auto_check_trigger = Some(trigger_label.clone());
                    if let Some(k) = schedule_key {
                        rt.fired_schedule_keys.insert(k);
                    }
                }

                let event_payload = AutoCheckEvent {
                    trigger: trigger_label.clone(),
                    checked_at,
                    total_repos: snapshots.len(),
                    need_pull_count: need_pull,
                    need_push_count: need_push,
                    conflict_count: conflicts,
                    skill_updates_count,
                    snapshots,
                    skills,
                };
                let _ = app.emit("reposync://auto-check-complete", &event_payload);

                if cfg_snapshot.auto_check.notify_on_changes
                    && (need_pull > 0 || need_push > 0 || conflicts > 0 || skill_updates_count > 0)
                {
                    let body = format!(
                        "{trigger_label}：待拉取 {need_pull} 个，待推送 {need_push} 个，需人工处理 {conflicts} 个，Skill 可更新 {skill_updates_count} 个"
                    );
                    let _ = app
                        .notification()
                        .builder()
                        .title("RepoSync 检测到仓库或 Skill 更新")
                        .body(body)
                        .show();
                }
            }

            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_config;
    use chrono::TimeZone;

    #[test]
    fn triggers_scheduled_once_per_day() {
        let cfg = default_config();
        let dt = Local.with_ymd_and_hms(2026, 12, 6, 9, 0, 10).unwrap();
        let mut fired = HashSet::new();

        let res = evaluate_trigger(&cfg, dt, Some(dt), &fired, 80.0, 0);
        assert!(res.is_some());
        let (label, key) = res.unwrap();
        assert!(label.contains("09:00"));
        fired.insert(key.unwrap());

        // 同一分钟再次检查不再重复触发
        assert!(evaluate_trigger(&cfg, dt, Some(dt), &fired, 80.0, 0).is_none());
    }

    #[test]
    fn triggers_idle_only_when_cpu_low_and_user_idle() {
        let mut cfg = default_config();
        cfg.auto_check.scheduled_enabled = false;
        cfg.auto_check.interval_enabled = false;
        cfg.auto_check.idle_enabled = true;
        cfg.auto_check.idle_max_cpu_percent = 25.0;
        cfg.auto_check.idle_min_user_idle_minutes = 5;
        cfg.auto_check.idle_cooldown_minutes = 20;

        let now = Local.with_ymd_and_hms(2026, 12, 6, 15, 0, 0).unwrap();
        let prev = Local.with_ymd_and_hms(2026, 12, 6, 14, 30, 0).unwrap();
        let fired = HashSet::new();

        // CPU 过高不触发
        assert!(evaluate_trigger(&cfg, now, Some(prev), &fired, 65.0, 600).is_none());
        // 空闲时间不够不触发
        assert!(evaluate_trigger(&cfg, now, Some(prev), &fired, 10.0, 120).is_none());
        // 同时满足则触发
        let hit = evaluate_trigger(&cfg, now, Some(prev), &fired, 12.0, 420);
        assert!(hit.is_some());
        assert!(hit.unwrap().0.contains("资源闲时检查"));
    }
}
