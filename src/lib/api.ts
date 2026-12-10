import { invoke } from "@tauri-apps/api/core";
import type {
  ActionResult,
  AppConfig,
  BackupRef,
  CliEnvStatus,
  CommitEntry,
  RepoSnapshot,
  SkillSnapshot,
  SkillUpdateReport,
  StashEntry,
  SyncPlanItem,
  SystemMetrics,
} from "../types/repo";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const api = {
  getConfig: () => invoke<AppConfig>("get_config"),
  updateConfig: (newConfig: AppConfig) => invoke<AppConfig>("update_config", { newConfig }),
  checkCliEnvironment: () => invoke<CliEnvStatus>("check_cli_environment"),

  getAutostartEnabled: () => invoke<boolean>("get_autostart_enabled"),
  setAutostartEnabled: (enabled: boolean) =>
    invoke<boolean>("set_autostart_enabled", { enabled }),

  scanAllRepos: (doFetch: boolean) => invoke<RepoSnapshot[]>("scan_all_repos", { doFetch }),
  inspectSingleRepo: (repoPath: string, doFetch: boolean) =>
    invoke<RepoSnapshot>("inspect_single_repo", { repoPath, doFetch }),

  gitFetch: (repoPath: string) => invoke<ActionResult>("git_fetch", { repoPath }),
  gitPullFf: (repoPath: string) => invoke<ActionResult>("git_pull_ff", { repoPath }),
  gitAlignPreCommit: (repoPath: string, syncRemote: boolean) =>
    invoke<ActionResult>("git_align_pre_commit", { repoPath, syncRemote }),

  gitCommit: (repoPath: string, commitMessage: string, selectedFiles?: string[]) =>
    invoke<ActionResult>("git_commit", {
      repoPath,
      commitMessage,
      selectedFiles: selectedFiles && selectedFiles.length > 0 ? selectedFiles : null,
    }),
  gitPushPreCommit: (repoPath: string) =>
    invoke<ActionResult>("git_push_pre_commit", { repoPath }),
  gitCreatePr: (repoPath: string, title: string, body: string) =>
    invoke<ActionResult>("git_create_pr", { repoPath, title, body }),
  gitMergePrSquash: (repoPath: string, subject: string) =>
    invoke<ActionResult>("git_merge_pr_squash", { repoPath, subject }),
  gitGovernedPushMerge: (
    repoPath: string,
    commitMessage: string,
    selectedFiles?: string[]
  ) =>
    invoke<ActionResult>("git_governed_push_merge", {
      repoPath,
      commitMessage,
      selectedFiles: selectedFiles && selectedFiles.length > 0 ? selectedFiles : null,
    }),

  gitCheckout: (repoPath: string, branch: string, createNew: boolean) =>
    invoke<ActionResult>("git_checkout", { repoPath, branch, createNew }),
  gitStashPush: (repoPath: string, message: string) =>
    invoke<ActionResult>("git_stash_push", { repoPath, message }),
  gitStashPop: (repoPath: string, index: number) =>
    invoke<ActionResult>("git_stash_pop", { repoPath, index }),
  gitStashDrop: (repoPath: string, index: number) =>
    invoke<ActionResult>("git_stash_drop", { repoPath, index }),
  gitListStashes: (repoPath: string) => invoke<StashEntry[]>("git_list_stashes", { repoPath }),

  gitCommitLog: (repoPath: string, limit = 15) =>
    invoke<CommitEntry[]>("git_commit_log", { repoPath, limit }),
  gitDiff: (repoPath: string, filePath?: string) =>
    invoke<string>("git_diff", { repoPath, filePath: filePath ?? null }),

  gitListBackups: (repoPath: string) => invoke<BackupRef[]>("git_list_backups", { repoPath }),
  gitRollbackBackup: (repoPath: string, refName: string) =>
    invoke<ActionResult>("git_rollback_backup", { repoPath, refName }),
  gitInstallGuardrails: (repoPath: string) =>
    invoke<ActionResult>("git_install_guardrails", { repoPath }),

  planSyncMode: (mode: "smart" | "arrive" | "leave") => invoke<SyncPlanItem[]>("plan_sync_mode", { mode }),
  executeArriveBatch: () => invoke<ActionResult[]>("execute_arrive_batch"),

  scanGlobalSkills: (doFetch: boolean) =>
    invoke<SkillSnapshot[]>("scan_global_skills", { doFetch }),
  updateSingleSkill: (
    repoRoot: string,
    skills: string[],
    dryRun: boolean,
    linkedWorkspaceRepo?: string | null
  ) =>
    invoke<SkillUpdateReport>("update_single_skill", {
      repoRoot,
      skills,
      dryRun,
      linkedWorkspaceRepo: linkedWorkspaceRepo ?? null,
    }),
  updateAllSkills: (dryRun: boolean) =>
    invoke<SkillUpdateReport[]>("update_all_skills", { dryRun }),

  getSystemMetrics: () => invoke<SystemMetrics>("get_system_metrics"),
  openRepoFolder: (repoPath: string) => invoke<void>("open_repo_folder", { repoPath }),
  openRepoTerminal: (repoPath: string) => invoke<void>("open_repo_terminal", { repoPath }),
  openRepoGithub: (remoteUrl: string) => invoke<void>("open_repo_github", { remoteUrl }),
};
