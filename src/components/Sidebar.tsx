import React from "react";
import {
  Clock,
  FolderGit2,
  GitPullRequest,
  RefreshCw,
  Settings,
  ShieldAlert,
  Sparkles,
  ArrowDownToLine,
  ArrowUpFromLine,
} from "lucide-react";
import type { RepoSnapshot, SkillSnapshot } from "../types/repo";
import { SwitchControl } from "./SwitchControl";

export type ActiveView =
  | "all"
  | "need_pull"
  | "need_push"
  | "attention"
  | "skills"
  | "auto_check"
  | "settings";

interface SidebarProps {
  activeView: ActiveView;
  onSelectView: (view: ActiveView) => void;
  repos: RepoSnapshot[];
  skills: SkillSnapshot[];
  autostartEnabled: boolean;
  autostartBusy: boolean;
  onToggleAutostart: (next: boolean) => void;
  autoCheckEnabled: boolean;
  onOpenArriveDryRun: () => void;
  onOpenLeaveDryRun: () => void;
  busyGlobal: boolean;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeView,
  onSelectView,
  repos,
  skills,
  autostartEnabled,
  autostartBusy,
  onToggleAutostart,
  autoCheckEnabled,
  onOpenArriveDryRun,
  onOpenLeaveDryRun,
  busyGlobal,
}) => {
  const pullCount = repos.filter(
    (r) => r.health === "fast_forwardable" || r.health === "squash_diverged"
  ).length;
  const pushCount = repos.filter(
    (r) => r.health === "local_dirty" || r.health === "local_ahead"
  ).length;
  const attentionCount = repos.filter(
    (r) =>
      r.health === "both_changed" ||
      r.health === "guardrail_blocked" ||
      r.health === "upstream_only"
  ).length;
  const skillUpdateCount = skills.filter((s) => s.status === "update_available").length;

  return (
    <aside className="sidebar" aria-label="主导航">
      <div className="brand">
        <div className="brand-mark" aria-hidden="true">
          <RefreshCw size={16} strokeWidth={2.2} />
        </div>
        <div>
          <div className="brand-title">RepoSync</div>
          <div className="brand-sub">双机 Git 同步中枢</div>
        </div>
      </div>

      <nav className="nav-section" aria-label="仓库视图">
        <div className="nav-label">工作区仓库</div>
        <button
          type="button"
          className="nav-item"
          data-active={activeView === "all"}
          onClick={() => onSelectView("all")}
        >
          <span className="nav-item-left">
            <FolderGit2 size={15} />
            <span>全部仓库</span>
          </span>
          <span className="nav-count">{repos.length}</span>
        </button>

        <button
          type="button"
          className="nav-item"
          data-active={activeView === "need_pull"}
          onClick={() => onSelectView("need_pull")}
        >
          <span className="nav-item-left">
            <ArrowDownToLine size={15} />
            <span>待拉取与对齐</span>
          </span>
          <span className="nav-count" data-tone={pullCount > 0 ? "ff" : undefined}>
            {pullCount}
          </span>
        </button>

        <button
          type="button"
          className="nav-item"
          data-active={activeView === "need_push"}
          onClick={() => onSelectView("need_push")}
        >
          <span className="nav-item-left">
            <GitPullRequest size={15} />
            <span>待规范推送合并</span>
          </span>
          <span className="nav-count" data-tone={pushCount > 0 ? "warn" : undefined}>
            {pushCount}
          </span>
        </button>

        <button
          type="button"
          className="nav-item"
          data-active={activeView === "attention"}
          onClick={() => onSelectView("attention")}
        >
          <span className="nav-item-left">
            <ShieldAlert size={15} />
            <span>冲突与门禁关注</span>
          </span>
          <span className="nav-count" data-tone={attentionCount > 0 ? "danger" : undefined}>
            {attentionCount}
          </span>
        </button>
      </nav>

      <div className="nav-section">
        <div className="nav-label">双机切换闭环</div>
        <button
          type="button"
          className="btn btn-primary"
          disabled={busyGlobal}
          onClick={onOpenArriveDryRun}
        >
          <ArrowDownToLine size={14} />
          <span>切机到达 一键快进</span>
        </button>
        <button
          type="button"
          className="btn"
          disabled={busyGlobal}
          onClick={onOpenLeaveDryRun}
        >
          <ArrowUpFromLine size={14} />
          <span>切机离开 一键上云</span>
        </button>
      </div>

      <nav className="nav-section" aria-label="自动化与设置">
        <div className="nav-label">技能、自动化与设置</div>
        <button
          type="button"
          className="nav-item"
          data-active={activeView === "skills"}
          onClick={() => onSelectView("skills")}
        >
          <span className="nav-item-left">
            <Sparkles size={15} />
            <span>全局 Skill 更新</span>
          </span>
          <span className="nav-count" data-tone={skillUpdateCount > 0 ? "ff" : undefined}>
            {skillUpdateCount > 0 ? skillUpdateCount : skills.length}
          </span>
        </button>

        <button
          type="button"
          className="nav-item"
          data-active={activeView === "auto_check"}
          onClick={() => onSelectView("auto_check")}
        >
          <span className="nav-item-left">
            <Clock size={15} />
            <span>自动检查机制</span>
          </span>
          <span className="nav-count" data-tone={autoCheckEnabled ? "ff" : undefined}>
            {autoCheckEnabled ? "开" : "关"}
          </span>
        </button>

        <button
          type="button"
          className="nav-item"
          data-active={activeView === "settings"}
          onClick={() => onSelectView("settings")}
        >
          <span className="nav-item-left">
            <Settings size={15} />
            <span>工作区与外观设置</span>
          </span>
        </button>
      </nav>

      <div className="sidebar-footer">
        <div className="quick-toggle-card">
          <div>
            <div className="quick-toggle-title">开机自动启动</div>
            <div className="quick-toggle-desc">
              {autostartEnabled ? "已开启托盘静默自启" : "未开启开机自启动"}
            </div>
          </div>
          <SwitchControl
            checked={autostartEnabled}
            disabled={autostartBusy}
            ariaLabel="一键设置或取消开机自启动"
            onChange={onToggleAutostart}
          />
        </div>
      </div>
    </aside>
  );
};
