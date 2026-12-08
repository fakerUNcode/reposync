import React from "react";
import {
  ArrowDownToLine,
  ExternalLink,
  FolderOpen,
  GitBranch,
  Link2,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { api } from "../lib/api";
import type { SkillSnapshot, SkillStatus, SkillUpdateReport } from "../types/repo";

export function skillBadgeInfo(status: SkillStatus): { label: string; tone: string } {
  switch (status) {
    case "up_to_date":
      return { label: "已是最新", tone: "synced" };
    case "update_available":
      return { label: "有上游更新", tone: "ff" };
    case "skipped_dirty":
      return { label: "有本地改动(跳过)", tone: "warn" };
    case "local_static":
      return { label: "本地静态目录", tone: "neutral" };
    case "attention":
      return { label: "需关注/异常", tone: "danger" };
  }
}

interface SkillsPanelProps {
  skills: SkillSnapshot[];
  skillRoots: string[];
  busy: boolean;
  lastReports: SkillUpdateReport[];
  onScanSkills: (doFetch: boolean) => Promise<void>;
  onUpdateSingle: (skill: SkillSnapshot) => Promise<void>;
  onUpdateAll: (dryRun: boolean) => Promise<void>;
}

export const SkillsPanel: React.FC<SkillsPanelProps> = ({
  skills,
  skillRoots,
  busy,
  lastReports,
  onScanSkills,
  onUpdateSingle,
  onUpdateAll,
}) => {
  const gitSkillsCount = skills.filter((s) => Boolean(s.repoRoot)).length;
  const updatableCount = skills.filter((s) => s.status === "update_available").length;
  const dirtySkippedCount = skills.filter((s) => s.status === "skipped_dirty").length;

  return (
    <div className="content-single" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="metrics-grid">
        <div className="metric-box">
          <div className="metric-label">已发现全局 Skill 组</div>
          <div className="metric-value">{skills.length}</div>
        </div>
        <div className="metric-box">
          <div className="metric-label">Git 托管可自动更新</div>
          <div className="metric-value">{gitSkillsCount}</div>
        </div>
        <div className="metric-box">
          <div className="metric-label">待更新 / 脏跳过</div>
          <div className="metric-value">
            {updatableCount} / {dirtySkippedCount}
          </div>
        </div>
      </div>

      <div className="panel-card">
        <div className="panel-heading">
          <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <Sparkles size={15} />
            <span>全局 Skill 仓库一键安全更新（源自 83f6c6b7 更新器）</span>
          </span>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <button
              type="button"
              className="btn btn-sm"
              disabled={busy}
              onClick={() => void onScanSkills(true)}
            >
              <RefreshCw size={12} />
              <span>检查全部 Skill 更新</span>
            </button>
            <button
              type="button"
              className="btn btn-sm"
              disabled={busy || gitSkillsCount === 0}
              onClick={() => void onUpdateAll(true)}
            >
              <ShieldCheck size={12} />
              <span>Dry-Run 预览</span>
            </button>
            <button
              type="button"
              className="btn btn-sm btn-primary"
              disabled={busy || gitSkillsCount === 0}
              onClick={() => void onUpdateAll(false)}
            >
              <ArrowDownToLine size={12} />
              <span>一键更新全部干净 Skill</span>
            </button>
          </div>
        </div>
        <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
          自动穿透 Windows NTFS Junction 与 macOS 符号链接溯源真实 `.git` 仓库（当前监控：{skillRoots.join(" , ")}），使用 OpenSSL 传输并在更新前自动建立回滚快照，遇到未提交改动的目录自动跳过。
        </div>
      </div>

      {lastReports.length > 0 && (
        <div className="panel-card">
          <h3 className="panel-heading">最近一次批量更新执行报告</h3>
          <div className="file-list" style={{ maxHeight: 160 }}>
            {lastReports.map((r) => (
              <div key={r.repoRoot} className="file-row">
                <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                  <strong>[{r.status.toUpperCase()}]</strong> {r.skills.join(", ")} — {r.detail}
                </span>
                {r.backupRef && <span className="mono-pill">已备份</span>}
              </div>
            ))}
          </div>
        </div>
      )}

      {skills.length === 0 ? (
        <div className="panel-card">
          <p style={{ margin: 0, color: "var(--ink-secondary)" }}>
            暂未扫描到全局 Skill，请点击右上角“检查全部 Skill 更新”或在设置中检查 Skill 目录配置。
          </p>
        </div>
      ) : (
        skills.map((s) => {
          const badge = skillBadgeInfo(s.status);
          const key = s.repoRoot ?? s.mountPaths[0] ?? s.skillNames.join("-");
          return (
            <article key={key} className="repo-card" style={{ cursor: "default" }}>
              <div className="repo-card-head">
                <div className="repo-name-row">
                  <span className="repo-name">{s.skillNames.join(" + ")}</span>
                  <span className="mono-pill">
                    <GitBranch size={11} style={{ verticalAlign: "-1px", marginRight: 4 }} />
                    {s.currentBranch}
                  </span>
                  {s.isLinkedMount && (
                    <span className="mono-pill">
                      <Link2 size={11} style={{ verticalAlign: "-1px", marginRight: 4 }} />
                      Junction / Symlink 挂载
                    </span>
                  )}
                  {s.behind > 0 && <span className="mono-pill">落后 {s.behind} 提交</span>}
                  {s.dirtyCount > 0 && <span className="mono-pill">未提交 {s.dirtyCount}</span>}
                </div>
                <span className="status-badge" data-tone={badge.tone}>
                  {badge.label}
                </span>
              </div>

              <div className="repo-meta">
                <span>{s.statusDetail}</span>
                {s.repoRoot && <span>仓库：{s.repoRoot}</span>}
                {s.linkedWorkspaceRepo && (
                  <span className="mono-pill" title="更新此 Skill 时，若同源工作区仓库干净将自动联动快进；若有未提交修改则严格隔离不覆盖">
                    联动工作区：{s.linkedWorkspaceRepo}
                  </span>
                )}
              </div>

              <div className="repo-commit-line" title={s.mountPaths.join(" | ")}>
                <span className="mono-pill" style={{ marginRight: 6 }}>
                  {s.latestHash || "-"}
                </span>
                <span>{s.latestDate}</span> <span>{s.latestSubject}</span>
              </div>

              <div className="repo-quick-actions">
                {s.repoRoot && (
                  <button
                    type="button"
                    className={
                      s.status === "update_available" ? "btn btn-sm btn-primary" : "btn btn-sm"
                    }
                    disabled={busy || s.status === "skipped_dirty"}
                    onClick={() => void onUpdateSingle(s)}
                  >
                    <ArrowDownToLine size={12} />
                    <span>安全快进更新</span>
                  </button>
                )}

                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    void api.openRepoFolder(s.repoRoot ?? s.mountPaths[0] ?? "")
                  }
                >
                  <FolderOpen size={12} />
                  <span>打开目录</span>
                </button>

                {s.remoteUrl && (
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => void api.openRepoGithub(s.remoteUrl!)}
                  >
                    <ExternalLink size={12} />
                    <span>上游仓库</span>
                  </button>
                )}
              </div>
            </article>
          );
        })
      )}
    </div>
  );
};
