export type RepoHealth =
  | "synced"
  | "fast_forwardable"
  | "squash_diverged"
  | "local_dirty"
  | "local_ahead"
  | "both_changed"
  | "upstream_only"
  | "guardrail_blocked"
  | "local_only";

export interface DirtyFile {
  status: string;
  path: string;
  sizeBytes: number;
}

export interface GuardrailIssue {
  code: string;
  severity: "block" | "warn";
  title: string;
  detail: string;
  path?: string | null;
}

export interface GuardrailReport {
  passed: boolean;
  hasPreCommitHook: boolean;
  hasPrePushHook: boolean;
  emailValid: boolean;
  configuredEmail: string;
  isOwnedRemote: boolean;
  remoteOwner?: string | null;
  issues: GuardrailIssue[];
}

export interface BranchSummary {
  name: string;
  upstream?: string | null;
  ahead: number;
  behind: number;
  isCurrent: boolean;
  latestHash: string;
  latestDate: string;
  latestSubject: string;
}

export interface RepoSnapshot {
  name: string;
  path: string;
  currentBranch: string;
  remoteName?: string | null;
  remoteUrl?: string | null;
  health: RepoHealth;
  healthSummary: string;
  mainAhead: number;
  mainBehind: number;
  preCommitAhead: number;
  preCommitBehind: number;
  preCommitTreeMatchesMain: boolean;
  dirtyFiles: DirtyFile[];
  stashCount: number;
  latestHash: string;
  latestDate: string;
  latestSubject: string;
  remoteNewCommits: string[];
  branches: BranchSummary[];
  guardrails: GuardrailReport;
  fetchOk: boolean;
  fetchError?: string | null;
  lastCheckedAt: string;
}

export interface CommitEntry {
  hash: string;
  shortHash: string;
  author: string;
  date: string;
  subject: string;
}

export interface StashEntry {
  index: number;
  refName: string;
  message: string;
  date: string;
}

export interface BackupRef {
  refName: string;
  shortName: string;
  commitHash: string;
  createdAt: string;
}

export interface ActionResult {
  ok: boolean;
  repoPath: string;
  action: string;
  message: string;
  logs: string[];
  prUrl?: string | null;
  backupRef?: string | null;
}

export interface SyncPlanItem {
  repoName: string;
  repoPath: string;
  health: RepoHealth;
  plannedAction: string;
  category: "pull" | "align" | "push" | "skill" | "skip" | string;
  safe: boolean;
  reason: string;
  suggestedCommitMessage?: string | null;
}

export type SkillStatus =
  | "up_to_date"
  | "update_available"
  | "skipped_dirty"
  | "local_static"
  | "attention";

export interface SkillSnapshot {
  skillNames: string[];
  mountPaths: string[];
  repoRoot?: string | null;
  linkedWorkspaceRepo?: string | null;
  remoteUrl?: string | null;
  currentBranch: string;
  ahead: number;
  behind: number;
  dirtyCount: number;
  isLinkedMount: boolean;
  latestHash: string;
  latestDate: string;
  latestSubject: string;
  status: SkillStatus;
  statusDetail: string;
  fetchOk: boolean;
  lastCheckedAt: string;
}

export interface SkillUpdateReport {
  repoRoot: string;
  skills: string[];
  status: string;
  detail: string;
  backupRef?: string | null;
}

export interface AutoCheckConfig {
  enabled: boolean;
  scheduledEnabled: boolean;
  scheduledTimes: string[];
  intervalEnabled: boolean;
  intervalMinutes: number;
  idleEnabled: boolean;
  idleMaxCpuPercent: number;
  idleMinUserIdleMinutes: number;
  idleCooldownMinutes: number;
  notifyOnChanges: boolean;
  autoFastForwardClean: boolean;
  includeSkills: boolean;
}

export interface AppConfig {
  workspaceRoots: string[];
  skillRoots: string[];
  maxScanDepth: number;
  ignoredRepoPaths: string[];
  githubUsername: string;
  noreplyEmail: string;
  maxFileSizeMb: number;
  minimizeToTrayOnClose: boolean;
  customGitPath: string;
  customGhPath: string;
  autoCheck: AutoCheckConfig;
}

export interface CliEnvStatus {
  gitOk: boolean;
  gitPath: string;
  gitVersion: string;
  ghOk: boolean;
  ghPath: string;
  ghVersion: string;
  ghAuthenticated: boolean;
  ghAccount?: string | null;
  ghAuthDetail: string;
}

export interface SystemMetrics {
  cpuUsagePercent: number;
  userIdleSeconds: number;
  isSystemIdleForSync: boolean;
  lastAutoCheckAt?: string | null;
  lastAutoCheckTrigger?: string | null;
  platform: string;
}

export interface AutoCheckEvent {
  trigger: string;
  checkedAt: string;
  totalRepos: number;
  needPullCount: number;
  needPushCount: number;
  conflictCount: number;
  skillUpdatesCount: number;
  snapshots: RepoSnapshot[];
  skills: SkillSnapshot[];
}

export type ThemeChoice = "system" | "light" | "dark";
