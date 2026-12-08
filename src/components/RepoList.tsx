import React from "react";
import {
  ArrowDownToLine,
  GitBranch,
  GitMerge,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import type { RepoHealth, RepoSnapshot } from "../types/repo";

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

interface RepoListProps {
  repos: RepoSnapshot[];
  selectedPath: string | null;
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onSelectRepo: (path: string) => void;
  busyRepoPath: string | null;
  onQuickFetch: (repo: RepoSnapshot) => void;
  onQuickPullFf: (repo: RepoSnapshot) => void;
  onQuickAlignPreCommit: (repo: RepoSnapshot) => void;
  onQuickGovernedPush: (repo: RepoSnapshot) => void;
  onQuickInstallGuardrails: (repo: RepoSnapshot) => void;
}

export const RepoList: React.FC<RepoListProps> = ({
  repos,
  selectedPath,
  searchQuery,
  onSearchChange,
  onSelectRepo,
  busyRepoPath,
  onQuickFetch,
  onQuickPullFf,
  onQuickAlignPreCommit,
  onQuickGovernedPush,
  onQuickInstallGuardrails,
}) => {
  const filtered = repos.filter((r) => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return true;
    return (
      r.name.toLowerCase().includes(q) ||
      r.path.toLowerCase().includes(q) ||
      r.currentBranch.toLowerCase().includes(q) ||
      r.healthSummary.toLowerCase().includes(q)
    );
  });

  return (
    <section className="repo-list-pane" aria-label="仓库状态列表">
      <div className="toolbar-row">
        <input
          type="search"
          className="search-input"
          placeholder="搜索仓库名、路径、分支或状态..."
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          aria-label="搜索仓库"
        />
        <span className="mono-pill">显示 {filtered.length} / {repos.length}</span>
      </div>

      {filtered.length === 0 ? (
        <div className="panel-card">
          <p style={{ margin: 0, color: "var(--ink-secondary)" }}>
            当前筛选条件下没有匹配的 Git 仓库。可点击顶部“一键检查全部仓库”或在设置中添加工作区目录。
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
                    <span className="mono-pill">变更 {repo.dirtyFiles.length} 文件</span>
                  )}
                  {repo.stashCount > 0 && (
                    <span className="mono-pill">Stash {repo.stashCount}</span>
                  )}
                </div>
                <span className="status-badge" data-tone={badge.tone}>
                  {badge.label}
                </span>
              </div>

              <div className="repo-meta">
                <span>{repo.healthSummary}</span>
                <span>最近检查 {repo.lastCheckedAt.slice(11)}</span>
              </div>

              <div className="repo-commit-line" title={repo.latestSubject}>
                <span className="mono-pill" style={{ marginRight: 6 }}>
                  {repo.latestHash || "init"}
                </span>
                <span>{repo.latestDate}</span>{" "}
                <span>{repo.latestSubject || "尚无提交记录"}</span>
              </div>

              <div
                className="repo-quick-actions"
                onClick={(e) => e.stopPropagation()}
              >
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={isBusy || !repo.remoteName}
                  onClick={() => onQuickFetch(repo)}
                >
                  <RefreshCw size={12} />
                  <span>Fetch</span>
                </button>

                {repo.health === "fast_forwardable" && (
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    disabled={isBusy}
                    onClick={() => onQuickPullFf(repo)}
                  >
                    <ArrowDownToLine size={12} />
                    <span>快进拉取</span>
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
                    <span>对齐 pre-commit</span>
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
                    <span>按规范推送并合并 PR</span>
                  </button>
                )}

                {(!repo.guardrails.hasPreCommitHook ||
                  !repo.guardrails.hasPrePushHook ||
                  !repo.guardrails.emailValid) && (
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={isBusy}
                    onClick={() => onQuickInstallGuardrails(repo)}
                  >
                    <ShieldCheck size={12} />
                    <span>安装治理钩子</span>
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
