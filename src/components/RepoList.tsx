import React, { useState } from "react";
import {
  ArrowDownToLine,
  ArrowUpFromLine,
  CheckCircle2,
  GitBranch,
  GitMerge,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Wand2,
} from "lucide-react";
import type { RepoHealth, RepoSnapshot, SkillSnapshot } from "../types/repo";

export function healthBadgeInfo(health: RepoHealth): { label: string; tone: string } {
  switch (health) {
    case "synced":
      return { label: "已同步", tone: "synced" };
    case "fast_forwardable":
      return { label: "可快进拉取", tone: "ff" };
    case "squash_diverged":
      return { label: "Squash 伪分叉", tone: "ff" };
    case "local_dirty":
      return { label: "本地有修改", tone: "warn" };
    case "local_ahead":
      return { label: "本地领先待合并", tone: "warn" };
    case "both_changed":
      return { label: "双端冲突风险", tone: "danger" };
    case "guardrail_blocked":
      return { label: "安全门禁拦截", tone: "danger" };
    case "upstream_only":
      return { label: "第三方只读上游", tone: "neutral" };
    case "local_only":
      return { label: "仅本地仓库", tone: "neutral" };
  }
}

type QuickFilter = "all" | "actionable" | "synced";

interface RepoListProps {
  repos: RepoSnapshot[];
  skills: SkillSnapshot[];
  selectedPath: string | null;
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onSelectRepo: (path: string) => void;
  busyGlobal: boolean;
  busyRepoPath: string | null;
  onOpenSmartSync: () => void;
  onOpenArriveDryRun: () => void;
  onOpenLeaveDryRun: () => void;
  onQuickFetch: (repo: RepoSnapshot) => void;
  onQuickPullFf: (repo: RepoSnapshot) => void;
  onQuickAlignPreCommit: (repo: RepoSnapshot) => void;
  onQuickGovernedPush: (repo: RepoSnapshot) => void;
  onQuickInstallGuardrails: (repo: RepoSnapshot) => void;
}

export const RepoList: React.FC<RepoListProps> = ({
  repos,
  skills,
  selectedPath,
  searchQuery,
  onSearchChange,
  onSelectRepo,
  busyGlobal,
  busyRepoPath,
  onOpenSmartSync,
  onOpenArriveDryRun,
  onOpenLeaveDryRun,
  onQuickFetch,
  onQuickPullFf,
  onQuickAlignPreCommit,
  onQuickGovernedPush,
  onQuickInstallGuardrails,
}) => {
  const [filter, setFilter] = useState<QuickFilter>("all");

  const pullOrAlignCount = repos.filter(
    (r) => r.health === "fast_forwardable" || r.health === "squash_diverged"
  ).length;
  const pushCount = repos.filter(
    (r) => r.health === "local_dirty" || r.health === "local_ahead"
  ).length;
  const dangerCount = repos.filter(
    (r) => r.health === "both_changed" || r.health === "guardrail_blocked"
  ).length;
  const skillUpdates = skills.filter((s) => s.status === "update_available").length;
  const totalActionable = pullOrAlignCount + pushCount + dangerCount + skillUpdates;

  const filtered = repos.filter((r) => {
    if (filter === "actionable") {
      if (r.health === "synced" || r.health === "local_only" || r.health === "upstream_only") {
        return false;
      }
    } else if (filter === "synced") {
      if (r.health !== "synced") return false;
    }
    const q = searchQuery.trim().toLowerCase();
    if (!q) return true;
    return (
      r.name.toLowerCase().includes(q) ||
      r.path.toLowerCase().includes(q) ||
      r.currentBranch.toLowerCase().includes(q) ||
      r.healthSummary.toLowerCase().includes(q)
    );
  });

  const heroTitle =
    totalActionable === 0
      ? "全部工作区与全局 Skill 已处于最新状态"
      : `发现 ${totalActionable} 项待同步更新`;

  const heroDesc =
    totalActionable === 0
      ? `共守护 ${repos.length} 个仓库与 ${skills.length} 组 Skill，现在可放心切换 Windows 与 macOS 设备。`
      : `待拉取/对齐 ${pullOrAlignCount} 个 | 待规范上云 ${pushCount} 个 | Skill 更新 ${skillUpdates} 组${dangerCount > 0 ? ` | 需人工关注 ${dangerCount} 个` : ""}`;

  return (
    <section className="repo-list-pane" aria-label="仓库状态列表">
      {/* 傻瓜式一键智能同步主控玻璃卡片 */}
      <div className="hero-glass-deck">
        <div className="hero-copy">
          <h2 className="hero-headline" style={{ display: "flex", alignItems: "center", gap: 8 }}>
            {totalActionable === 0 ? (
              <CheckCircle2 size={18} style={{ color: "var(--status-synced)" }} />
            ) : (
              <Wand2 size={18} style={{ color: "var(--accent)" }} />
            )}
            <span>{heroTitle}</span>
          </h2>
          <div className="hero-desc">{heroDesc}</div>
        </div>
        <div className="hero-actions">
          <button
            type="button"
            className="btn btn-primary btn-hero"
            disabled={busyGlobal}
            onClick={onOpenSmartSync}
          >
            <Wand2 size={15} />
            <span>一键智能同步全部</span>
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={busyGlobal}
            onClick={onOpenArriveDryRun}
          >
            <ArrowDownToLine size={13} />
            <span>仅快进拉取</span>
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={busyGlobal}
            onClick={onOpenLeaveDryRun}
          >
            <ArrowUpFromLine size={13} />
            <span>仅规范上云</span>
          </button>
        </div>
      </div>

      {/* 简洁搜索与三态快筛 */}
      <div className="toolbar-row">
        <div className="segmented" role="tablist" aria-label="仓库状态筛选">
          <button
            type="button"
            role="tab"
            aria-selected={filter === "all"}
            data-active={filter === "all"}
            onClick={() => setFilter("all")}
          >
            全部 ({repos.length})
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={filter === "actionable"}
            data-active={filter === "actionable"}
            onClick={() => setFilter("actionable")}
          >
            需处理 ({pullOrAlignCount + pushCount + dangerCount})
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={filter === "synced"}
            data-active={filter === "synced"}
            onClick={() => setFilter("synced")}
          >
            已同步 ({repos.filter((r) => r.health === "synced").length})
          </button>
        </div>

        <input
          type="search"
          className="search-input"
          placeholder="搜索仓库名、分支或状态..."
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          aria-label="搜索仓库"
        />
      </div>

      {filtered.length === 0 ? (
        <div className="panel-card">
          <p style={{ margin: 0, color: "var(--ink-secondary)" }}>
            当前筛选条件下没有仓库。点击“全部”或顶部“刷新远程”即可重新体检。
          </p>
        </div>
      ) : (
        filtered.map((repo) => {
          const badge = healthBadgeInfo(repo.health);
          const isBusy = busyRepoPath === repo.path;
          const canGovernedPush =
            repo.guardrails.isOwnedRemote &&
            repo.guardrails.passed &&
            repo.mainBehind === 0 &&
            (repo.dirtyFiles.length > 0 || repo.mainAhead > 0 || repo.preCommitAhead > 0);
          const needsHooks =
            !repo.guardrails.hasPreCommitHook ||
            !repo.guardrails.hasPrePushHook ||
            !repo.guardrails.emailValid;

          return (
            <article
              key={repo.path}
              className="repo-card"
              data-selected={selectedPath === repo.path}
              onClick={() => onSelectRepo(repo.path)}
            >
              <div className="repo-card-head">
                <div className="repo-name-row">
                  <span className="repo-name">{repo.name}</span>
                  <span className="mono-pill">
                    <GitBranch size={11} style={{ verticalAlign: "-1px", marginRight: 4 }} />
                    {repo.currentBranch}
                  </span>
                  {repo.mainBehind > 0 && (
                    <span className="mono-pill">main -{repo.mainBehind}</span>
                  )}
                  {repo.mainAhead > 0 && (
                    <span className="mono-pill">main +{repo.mainAhead}</span>
                  )}
                  {repo.dirtyFiles.length > 0 && (
                    <span className="mono-pill">变更 {repo.dirtyFiles.length}</span>
                  )}
                </div>
                <span className="status-badge" data-tone={badge.tone}>
                  {badge.label}
                </span>
              </div>

              <div className="repo-meta">
                <span>{repo.healthSummary}</span>
              </div>

              <div className="repo-commit-line" title={repo.latestSubject}>
                <span className="mono-pill" style={{ marginRight: 6 }}>
                  {repo.latestHash || "init"}
                </span>
                <span>{repo.latestDate}</span>{" "}
                <span>{repo.latestSubject || "尚无提交记录"}</span>
              </div>

              {/* 每张卡片仅保留当下最明确的智能推荐主动作 + 轻量刷新，拒绝按钮杂乱 */}
              <div
                className="repo-quick-actions"
                onClick={(e) => e.stopPropagation()}
              >
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  {repo.health === "fast_forwardable" && (
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      disabled={isBusy}
                      onClick={() => onQuickPullFf(repo)}
                    >
                      <ArrowDownToLine size={12} />
                      <span>一键快进拉取</span>
                    </button>
                  )}

                  {repo.health === "squash_diverged" && (
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      disabled={isBusy}
                      onClick={() => onQuickAlignPreCommit(repo)}
                    >
                      <Sparkles size={12} />
                      <span>双端消除伪分叉</span>
                    </button>
                  )}

                  {canGovernedPush && (
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      disabled={isBusy}
                      onClick={() => onQuickGovernedPush(repo)}
                    >
                      <GitMerge size={12} />
                      <span>一键规范上云</span>
                    </button>
                  )}

                  {needsHooks && repo.guardrails.isOwnedRemote && (
                    <button
                      type="button"
                      className="btn btn-sm"
                      disabled={isBusy}
                      onClick={() => onQuickInstallGuardrails(repo)}
                    >
                      <ShieldCheck size={12} />
                      <span>一键修复治理钩子</span>
                    </button>
                  )}
                </div>

                {repo.remoteName && (
                  <button
                    type="button"
                    className="btn btn-sm btn-subtle"
                    disabled={isBusy}
                    onClick={() => onQuickFetch(repo)}
                    title="仅从远程拉取最新状态"
                  >
                    <RefreshCw size={12} />
                    <span>{isBusy ? "执行中..." : "刷新"}</span>
                  </button>
                )}
              </div>
            </article>
          );
        })
      )}
    </section>
  );
};
