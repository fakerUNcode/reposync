import React, { useEffect, useState } from "react";
import {
  Archive,
  ArchiveRestore,
  ArrowDownToLine,
  ArrowUpFromLine,
  ExternalLink,
  FileDiff,
  FolderOpen,
  GitBranch,
  GitCommitHorizontal,
  GitMerge,
  GitPullRequest,
  History,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Terminal,
  Trash2,
} from "lucide-react";
import { api } from "../lib/api";
import type {
  ActionResult,
  BackupRef,
  CommitEntry,
  RepoSnapshot,
  StashEntry,
} from "../types/repo";
import { healthBadgeInfo } from "./RepoList";

interface RepoInspectorProps {
  repo: RepoSnapshot | null;
  busy: boolean;
  onRunAction: (label: string, fn: () => Promise<ActionResult>) => Promise<void>;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

export const RepoInspector: React.FC<RepoInspectorProps> = ({
  repo,
  busy,
  onRunAction,
}) => {
  const [commitMsg, setCommitMsg] = useState("");
  const [selectedFiles, setSelectedFiles] = useState<string[]>([]);
  const [newBranchName, setNewBranchName] = useState("");
  const [stashMessage, setStashMessage] = useState("");
  const [diffText, setDiffText] = useState<string | null>(null);
  const [commits, setCommits] = useState<CommitEntry[]>([]);
  const [stashes, setStashes] = useState<StashEntry[]>([]);
  const [backups, setBackups] = useState<BackupRef[]>([]);
  const [activeTab, setActiveTab] = useState<"actions" | "diff" | "history" | "safety">("actions");

  useEffect(() => {
    if (!repo) return;
    setCommitMsg(
      repo.dirtyFiles.length > 0
        ? `chore(${repo.name}): sync ${repo.dirtyFiles.length} local file(s)`
        : ""
    );
    setSelectedFiles(repo.dirtyFiles.map((f) => f.path));
    setDiffText(null);
    void refreshDetails(repo.path);
  }, [repo?.path, repo?.lastCheckedAt, repo?.latestHash, repo?.stashCount]);

  async function refreshDetails(repoPath: string) {
    try {
      const [c, s, b] = await Promise.all([
        api.gitCommitLog(repoPath, 12),
        api.gitListStashes(repoPath),
        api.gitListBackups(repoPath),
      ]);
      setCommits(c);
      setStashes(s);
      setBackups(b);
    } catch {
      // 浏览器预览模式忽略
    }
  }

  async function loadDiff(filePath?: string) {
    if (!repo) return;
    try {
      const text = await api.gitDiff(repo.path, filePath);
      setDiffText(text);
      setActiveTab("diff");
    } catch (e) {
      setDiffText(`读取 Diff 失败: ${String(e)}`);
    }
  }

  if (!repo) {
    return (
      <aside className="inspector-pane" aria-label="仓库全功能操作台">
        <div className="panel-card">
          <h2 className="panel-heading">选择一个仓库</h2>
          <p style={{ margin: 0, color: "var(--ink-secondary)" }}>
            点击左侧任意仓库卡片即可使用完整 Git 操作台（提交、推送、创建与 Squash 合并 PR、分支切换、Stash、Diff、快照回滚及治理钩子安装）。
          </p>
        </div>
      </aside>
    );
  }

  const badge = healthBadgeInfo(repo.health);

  const toggleFile = (filePath: string) => {
    setSelectedFiles((prev) =>
      prev.includes(filePath) ? prev.filter((p) => p !== filePath) : [...prev, filePath]
    );
  };

  return (
    <aside className="inspector-pane" aria-label="仓库全功能操作台">
      <div className="inspector-banner">
        <span>当前选中仓库操作台</span>
        <span className="mono-pill">{repo.currentBranch}</span>
      </div>
      <div className="panel-card">
        <div className="panel-heading">
          <span>{repo.name}</span>
          <span className="status-badge" data-tone={badge.tone}>
            {badge.label}
          </span>
        </div>
        <div style={{ fontSize: 11.5, color: "var(--ink-secondary)", wordBreak: "break-all" }}>
          {repo.path}
        </div>
        <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => void api.openRepoFolder(repo.path)}
          >
            <FolderOpen size={12} />
            <span>打开文件夹</span>
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => void api.openRepoTerminal(repo.path)}
          >
            <Terminal size={12} />
            <span>打开终端</span>
          </button>
          {repo.remoteUrl && (
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => void api.openRepoGithub(repo.remoteUrl!)}
            >
              <ExternalLink size={12} />
              <span>GitHub</span>
            </button>
          )}
        </div>
      </div>

      {/* 子视图分段切换 */}
      <div className="segmented" role="tablist" aria-label="检视面板切换">
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "actions"}
          data-active={activeTab === "actions"}
          onClick={() => setActiveTab("actions")}
        >
          Git 操作
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "diff"}
          data-active={activeTab === "diff"}
          onClick={() => void loadDiff()}
        >
          差异 Diff
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "history"}
          data-active={activeTab === "history"}
          onClick={() => setActiveTab("history")}
        >
          历史与 Stash
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "safety"}
          data-active={activeTab === "safety"}
          onClick={() => setActiveTab("safety")}
        >
          门禁与快照
        </button>
      </div>

      {activeTab === "actions" && (
        <>
          {/* 一键 Skill 规范全流程区 */}
          <div className="panel-card">
            <h3 className="panel-heading">
              <span>Skill 规范提交流程</span>
              <span className="mono-pill">pre-commit → PR Squash</span>
            </h3>
            <textarea
              className="text-area"
              rows={2}
              placeholder="输入规范 Commit Message（如 feat: ... / docs: ...）"
              value={commitMsg}
              onChange={(e) => setCommitMsg(e.target.value)}
            />
            <button
              type="button"
              className="btn btn-primary"
              disabled={busy || !repo.guardrails.isOwnedRemote || !repo.guardrails.passed}
              onClick={() =>
                void onRunAction("按 Skill 规范一键推送合并", () =>
                  api.gitGovernedPushMerge(repo.path, commitMsg, selectedFiles)
                )
              }
            >
              <GitMerge size={14} />
              <span>一键提交、推 pre-commit 并 Squash 合并到 main</span>
            </button>

            <div className="action-grid">
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || !repo.remoteName}
                onClick={() => void onRunAction("Fetch 远程", () => api.gitFetch(repo.path))}
              >
                <RefreshCw size={12} />
                <span>Fetch 拉取信息</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || !repo.remoteName}
                onClick={() =>
                  void onRunAction("快进拉取", () => api.gitPullFf(repo.path))
                }
              >
                <ArrowDownToLine size={12} />
                <span>Pull 快进 (ff-only)</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || repo.dirtyFiles.length === 0 || !repo.guardrails.passed}
                onClick={() =>
                  void onRunAction("暂存并提交至 pre-commit", () =>
                    api.gitCommit(repo.path, commitMsg, selectedFiles)
                  )
                }
              >
                <GitCommitHorizontal size={12} />
                <span>仅提交 pre-commit</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || !repo.guardrails.isOwnedRemote}
                onClick={() =>
                  void onRunAction("推送 pre-commit", () => api.gitPushPreCommit(repo.path))
                }
              >
                <ArrowUpFromLine size={12} />
                <span>Push pre-commit</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || !repo.guardrails.isOwnedRemote}
                onClick={() =>
                  void onRunAction("创建 GitHub PR", () =>
                    api.gitCreatePr(
                      repo.path,
                      commitMsg || `sync(${repo.name}): update from pre-commit`,
                      "Created via RepoSync"
                    )
                  )
                }
              >
                <GitPullRequest size={12} />
                <span>创建 GitHub PR</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || !repo.guardrails.isOwnedRemote}
                onClick={() =>
                  void onRunAction("Squash & Merge PR", () =>
                    api.gitMergePrSquash(repo.path, commitMsg)
                  )
                }
              >
                <GitMerge size={12} />
                <span>Squash 合并 PR</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy}
                onClick={() =>
                  void onRunAction("本地对齐 pre-commit", () =>
                    api.gitAlignPreCommit(repo.path, false)
                  )
                }
              >
                <GitBranch size={12} />
                <span>本地对齐 pre-commit</span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || !repo.guardrails.isOwnedRemote}
                onClick={() =>
                  void onRunAction("双端对齐 pre-commit", () =>
                    api.gitAlignPreCommit(repo.path, true)
                  )
                }
              >
                <GitBranch size={12} />
                <span>双端对齐 pre-commit</span>
              </button>
            </div>
          </div>

          {/* 未提交文件列表 */}
          <div className="panel-card">
            <h3 className="panel-heading">
              <span>工作区变更文件 ({repo.dirtyFiles.length})</span>
              {repo.dirtyFiles.length > 0 && (
                <button type="button" className="btn btn-sm btn-subtle" onClick={() => void loadDiff()}>
                  <FileDiff size={12} />
                  <span>查看全部 Diff</span>
                </button>
              )}
            </h3>
            {repo.dirtyFiles.length === 0 ? (
              <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>工作区完全干净</div>
            ) : (
              <div className="file-list">
                {repo.dirtyFiles.map((f) => (
                  <label key={f.path} className="file-row">
                    <span style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
                      <input
                        type="checkbox"
                        checked={selectedFiles.includes(f.path)}
                        onChange={() => toggleFile(f.path)}
                      />
                      <span style={{ fontWeight: 600 }}>{f.status}</span>
                      <span
                        style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
                        title={f.path}
                      >
                        {f.path}
                      </span>
                    </span>
                    <span style={{ color: "var(--ink-secondary)", flexShrink: 0 }}>
                      {formatBytes(f.sizeBytes)}
                    </span>
                  </label>
                ))}
              </div>
            )}
          </div>

          {/* 分支切换与新建 */}
          <div className="panel-card">
            <h3 className="panel-heading">
              <span>分支管理</span>
              <span className="mono-pill">当前 {repo.currentBranch}</span>
            </h3>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              {repo.branches.map((b) => (
                <button
                  key={b.name}
                  type="button"
                  className={b.isCurrent ? "btn btn-sm btn-primary" : "btn btn-sm"}
                  disabled={busy || b.isCurrent}
                  onClick={() =>
                    void onRunAction(`切换分支 ${b.name}`, () =>
                      api.gitCheckout(repo.path, b.name, false)
                    )
                  }
                >
                  <GitBranch size={11} />
                  <span>{b.name}</span>
                  {(b.ahead > 0 || b.behind > 0) && (
                    <span>
                      +{b.ahead}/-{b.behind}
                    </span>
                  )}
                </button>
              ))}
            </div>
            <div style={{ display: "flex", gap: 6 }}>
              <input
                type="text"
                className="text-input"
                placeholder="新分支名称（如 feat/xxx）"
                value={newBranchName}
                onChange={(e) => setNewBranchName(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || !newBranchName.trim()}
                onClick={() => {
                  const target = newBranchName.trim();
                  setNewBranchName("");
                  void onRunAction(`新建分支 ${target}`, () =>
                    api.gitCheckout(repo.path, target, true)
                  );
                }}
              >
                新建并切换
              </button>
            </div>
          </div>
        </>
      )}

      {activeTab === "diff" && (
        <div className="panel-card">
          <h3 className="panel-heading">
            <span>未提交差异 (git diff HEAD)</span>
            <button type="button" className="btn btn-sm" onClick={() => void loadDiff()}>
              刷新 Diff
            </button>
          </h3>
          <pre className="code-block">{diffText ?? "点击刷新加载差异..."}</pre>
          {repo.remoteNewCommits.length > 0 && (
            <>
              <h4 style={{ margin: "6px 0 0", fontSize: 12.5 }}>远程待拉取新提交</h4>
              <pre className="code-block">{repo.remoteNewCommits.join("\n")}</pre>
            </>
          )}
        </div>
      )}

      {activeTab === "history" && (
        <>
          <div className="panel-card">
            <h3 className="panel-heading">
              <span>Stash 暂存区 ({stashes.length})</span>
            </h3>
            <div style={{ display: "flex", gap: 6 }}>
              <input
                type="text"
                className="text-input"
                placeholder="Stash 备注（可留空）"
                value={stashMessage}
                onChange={(e) => setStashMessage(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || repo.dirtyFiles.length === 0}
                onClick={() => {
                  const m = stashMessage;
                  setStashMessage("");
                  void onRunAction("Stash 暂存", () => api.gitStashPush(repo.path, m));
                }}
              >
                <Archive size={12} />
                <span>暂存</span>
              </button>
            </div>
            {stashes.length === 0 ? (
              <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>暂无 Stash 记录</div>
            ) : (
              stashes.map((s) => (
                <div key={s.refName} className="file-row">
                  <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                    {s.refName} {s.message}
                  </span>
                  <span style={{ display: "flex", gap: 4 }}>
                    <button
                      type="button"
                      className="btn btn-sm"
                      disabled={busy}
                      onClick={() =>
                        void onRunAction(`恢复 ${s.refName}`, () =>
                          api.gitStashPop(repo.path, s.index)
                        )
                      }
                    >
                      <ArchiveRestore size={11} />
                      <span>Pop</span>
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm btn-danger"
                      disabled={busy}
                      onClick={() =>
                        void onRunAction(`删除 ${s.refName}`, () =>
                          api.gitStashDrop(repo.path, s.index)
                        )
                      }
                    >
                      <Trash2 size={11} />
                    </button>
                  </span>
                </div>
              ))
            )}
          </div>

          <div className="panel-card">
            <h3 className="panel-heading">
              <span>最近提交历史</span>
              <History size={13} />
            </h3>
            <div className="file-list" style={{ maxHeight: 280 }}>
              {commits.map((c) => (
                <div key={c.hash} className="file-row" style={{ flexDirection: "column", alignItems: "flex-start", gap: 2 }}>
                  <div>
                    <strong>{c.shortHash}</strong> {c.date} {c.author}
                  </div>
                  <div style={{ fontFamily: "var(--font-body)", color: "var(--ink-secondary)" }}>
                    {c.subject}
                  </div>
                </div>
              ))}
            </div>
          </div>
        </>
      )}

      {activeTab === "safety" && (
        <>
          <div className="panel-card">
            <h3 className="panel-heading">
              <span>tech-orator 安全门禁</span>
              <button
                type="button"
                className="btn btn-sm btn-primary"
                disabled={busy}
                onClick={() =>
                  void onRunAction("安装治理钩子与匿名邮箱", () =>
                    api.gitInstallGuardrails(repo.path)
                  )
                }
              >
                <ShieldCheck size={12} />
                <span>一键修复钩子与邮箱</span>
              </button>
            </h3>
            <div className="setting-row">
              <span>匿名提交邮箱</span>
              <span className="mono-pill">
                {repo.guardrails.emailValid ? "已合规" : "未合规"}
              </span>
            </div>
            <div className="setting-row">
              <span>pre-commit / pre-push 钩子</span>
              <span className="mono-pill">
                {repo.guardrails.hasPreCommitHook ? "已装" : "缺"} /{" "}
                {repo.guardrails.hasPrePushHook ? "已装" : "缺"}
              </span>
            </div>
            <div className="setting-row">
              <span>远程归属权</span>
              <span className="mono-pill">
                {repo.guardrails.isOwnedRemote
                  ? `自有 (${repo.guardrails.remoteOwner ?? ""})`
                  : `外部 (${repo.guardrails.remoteOwner ?? "无远程"})`}
              </span>
            </div>
            {repo.guardrails.issues.map((issue, idx) => (
              <div
                key={`${issue.code}-${idx}`}
                className="status-badge"
                data-tone={issue.severity === "block" ? "danger" : "warn"}
                style={{ whiteSpace: "normal", borderRadius: 8, padding: "8px 10px" }}
              >
                <div>
                  <strong>{issue.title}</strong>：{issue.detail}
                </div>
              </div>
            ))}
          </div>

          <div className="panel-card">
            <h3 className="panel-heading">
              <span>本地同步回滚快照 ({backups.length})</span>
            </h3>
            {backups.length === 0 ? (
              <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
                执行同步/提交/合并前会自动创建 refs/sync-backup/* 快照，此处支持一键安全回滚。
              </div>
            ) : (
              backups.map((b) => (
                <div key={b.refName} className="file-row">
                  <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                    {b.shortName} ({b.commitHash})
                  </span>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={busy}
                    onClick={() =>
                      void onRunAction(`回滚至 ${b.shortName}`, () =>
                        api.gitRollbackBackup(repo.path, b.refName)
                      )
                    }
                  >
                    <RotateCcw size={11} />
                    <span>回滚</span>
                  </button>
                </div>
              ))
            )}
          </div>
        </>
      )}
    </aside>
  );
};
