//! RepoSync 核心数据模型
//! 定义前后端 IPC 通信所需的全部结构，确保 TypeScript 与 Rust 字段一一对应。

use serde::{Deserialize, Serialize};

/// 仓库综合健康状态（9 种精细分类，决定默认安全动作与 UI 徽章颜色）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoHealth {
    /// 工作区干净且 main / pre-commit 均与远程同步
    Synced,
    /// 工作区干净且本地落后远程，可安全 fast-forward
    FastForwardable,
    /// pre-commit 因历史 Squash Merge 与远程分叉，但与 main 树差异为空，可无损对齐
    SquashDiverged,
    /// 仅本地存在未提交修改（远程无新提交），且为自有仓库
    LocalDirty,
    /// 仅本地有领先提交待推送（远程无新提交），且为自有仓库
    LocalAhead,
    /// 双端同时存在变更（本地有改动/提交且远程也有新提交），禁止自动合并，需人工处理
    BothChanged,
    /// 远程仓库属于第三方只读上游，禁止盲推
    UpstreamOnly,
    /// 触发安全门禁阻断（如含敏感凭证、超大文件或非匿名邮箱）
    GuardrailBlocked,
    /// 未配置任何远程仓库的纯本地仓库
    LocalOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirtyFile {
    pub status: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardrailIssue {
    pub code: String,
    pub severity: String, // "block" | "warn"
    pub title: String,
    pub detail: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardrailReport {
    pub passed: bool,
    pub has_pre_commit_hook: bool,
    pub has_pre_push_hook: bool,
    pub email_valid: bool,
    pub configured_email: String,
    pub is_owned_remote: bool,
    pub remote_owner: Option<String>,
    pub issues: Vec<GuardrailIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchSummary {
    pub name: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub is_current: bool,
    pub latest_hash: String,
    pub latest_date: String,
    pub latest_subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoSnapshot {
    pub name: String,
    pub path: String,
    pub current_branch: String,
    pub remote_name: Option<String>,
    pub remote_url: Option<String>,
    pub health: RepoHealth,
    pub health_summary: String,
    pub main_ahead: u32,
    pub main_behind: u32,
    pub pre_commit_ahead: u32,
    pub pre_commit_behind: u32,
    pub pre_commit_tree_matches_main: bool,
    pub dirty_files: Vec<DirtyFile>,
    pub stash_count: usize,
    pub latest_hash: String,
    pub latest_date: String,
    pub latest_subject: String,
    pub remote_new_commits: Vec<String>,
    pub branches: Vec<BranchSummary>,
    pub guardrails: GuardrailReport,
    pub fetch_ok: bool,
    pub fetch_error: Option<String>,
    pub last_checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitEntry {
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StashEntry {
    pub index: usize,
    pub ref_name: String,
    pub message: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRef {
    pub ref_name: String,
    pub short_name: String,
    pub commit_hash: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub ok: bool,
    pub repo_path: String,
    pub action: String,
    pub message: String,
    pub logs: Vec<String>,
    pub pr_url: Option<String>,
    pub backup_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlanItem {
    pub repo_name: String,
    pub repo_path: String,
    pub health: RepoHealth,
    pub planned_action: String,
    /// 执行类别: "pull" | "align" | "push" | "skill" | "skip"
    pub category: String,
    pub safe: bool,
    pub reason: String,
    pub suggested_commit_message: Option<String>,
}

/// 全局 Skill 健康状态（复用 83f6c6b7 全局 skill 更新器语义）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SkillStatus {
    /// 已是最新（与上游一致）
    UpToDate,
    /// 远程有新更新可安全快进拉取
    UpdateAvailable,
    /// 工作区存在未提交改动，自动跳过防止覆盖
    SkippedDirty,
    /// 本地静态目录（未绑定 .git 仓库）
    LocalStatic,
    /// 分叉或网络异常需关注
    Attention,
}

/// 单个已挂载全局 Skill 或外置 Skill 仓库快照
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSnapshot {
    pub skill_names: Vec<String>,
    pub mount_paths: Vec<String>,
    pub repo_root: Option<String>,
    /// 若工作区根目录中存在指向同一上游的独立克隆仓库（如 D:\workspace\tech-orator），记录其路径以便安全联动
    pub linked_workspace_repo: Option<String>,
    pub remote_url: Option<String>,
    pub current_branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub dirty_count: usize,
    pub is_linked_mount: bool,
    pub latest_hash: String,
    pub latest_date: String,
    pub latest_subject: String,
    pub status: SkillStatus,
    pub status_detail: String,
    pub fetch_ok: bool,
    pub last_checked_at: String,
}

/// 全局 Skill 更新结果条目
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillUpdateReport {
    pub repo_root: String,
    pub skills: Vec<String>,
    pub status: String, // "updated" | "up-to-date" | "skipped-dirty" | "would-pull" | "error"
    pub detail: String,
    pub backup_ref: Option<String>,
}

fn default_true() -> bool {
    true
}

pub fn default_skill_roots_vec() -> Vec<String> {
    let mut roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".gemini").join("config").join("skills").to_string_lossy().to_string());
        roots.push(home.join(".gemini").join("antigravity").join("skills").to_string_lossy().to_string());
        roots.push(home.join(".agents").join("skills").to_string_lossy().to_string());
    }
    #[cfg(target_os = "windows")]
    {
        roots.push(r"D:\office-tools\dev tool\external-skills".to_string());
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join("external-skills").to_string_lossy().to_string());
        }
    }
    roots
}

/// 自动检查机制配置（定时检查 + 固定间隔检查 + 电脑资源闲时自动检查）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoCheckConfig {
    /// 是否启用后台自动检查总开关
    pub enabled: bool,
    /// 1. 定时检查（每日指定 HH:MM 时间点）
    pub scheduled_enabled: bool,
    pub scheduled_times: Vec<String>,
    /// 2. 隔段时间自动检查（固定分钟间隔）
    pub interval_enabled: bool,
    pub interval_minutes: u64,
    /// 3. 电脑资源闲时自动检查（CPU 占用低 + 用户键鼠空闲超时）
    pub idle_enabled: bool,
    pub idle_max_cpu_percent: f32,
    pub idle_min_user_idle_minutes: u64,
    pub idle_cooldown_minutes: u64,
    /// 发现远程更新或待推送修改时发送系统桌面通知
    pub notify_on_changes: bool,
    /// 自动检查时是否对工作区完全干净且可安全快进的仓库执行自动快进（默认关闭，仅提醒更安全）
    pub auto_fast_forward_clean: bool,
    /// 后台自动检查时同步检查全局 Skill 仓库更新
    #[serde(default = "default_true")]
    pub include_skills: bool,
}

impl Default for AutoCheckConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            scheduled_enabled: true,
            scheduled_times: vec![
                "09:00".to_string(),
                "12:30".to_string(),
                "18:30".to_string(),
                "22:00".to_string(),
            ],
            interval_enabled: true,
            interval_minutes: 30,
            idle_enabled: true,
            idle_max_cpu_percent: 25.0,
            idle_min_user_idle_minutes: 5,
            idle_cooldown_minutes: 20,
            notify_on_changes: true,
            auto_fast_forward_clean: false,
            include_skills: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub workspace_roots: Vec<String>,
    #[serde(default = "default_skill_roots_vec")]
    pub skill_roots: Vec<String>,
    pub max_scan_depth: usize,
    pub ignored_repo_paths: Vec<String>,
    pub github_username: String,
    pub noreply_email: String,
    pub max_file_size_mb: u64,
    pub minimize_to_tray_on_close: bool,
    #[serde(default)]
    pub custom_git_path: String,
    #[serde(default)]
    pub custom_gh_path: String,
    pub auto_check: AutoCheckConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliEnvStatus {
    pub git_ok: bool,
    pub git_path: String,
    pub git_version: String,
    pub gh_ok: bool,
    pub gh_path: String,
    pub gh_version: String,
    pub gh_authenticated: bool,
    pub gh_account: Option<String>,
    pub gh_auth_detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetrics {
    pub cpu_usage_percent: f32,
    pub user_idle_seconds: u64,
    pub is_system_idle_for_sync: bool,
    pub last_auto_check_at: Option<String>,
    pub last_auto_check_trigger: Option<String>,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoCheckEvent {
    pub trigger: String,
    pub checked_at: String,
    pub total_repos: usize,
    pub need_pull_count: usize,
    pub need_push_count: usize,
    pub conflict_count: usize,
    #[serde(default)]
    pub skill_updates_count: usize,
    pub snapshots: Vec<RepoSnapshot>,
    #[serde(default)]
    pub skills: Vec<SkillSnapshot>,
}
