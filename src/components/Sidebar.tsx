import React from "react";
import {
  Clock,
  FolderGit2,
  RefreshCw,
  Settings,
  Sparkles,
  Wand2,
} from "lucide-react";
import type { RepoSnapshot, SkillSnapshot } from "../types/repo";
import { SwitchControl } from "./SwitchControl";

export type ActiveView = "workbench" | "skills" | "auto_check" | "settings";

interface SidebarProps {
  activeView: ActiveView;
  onSelectView: (view: ActiveView) => void;
  repos: RepoSnapshot[];
  skills: SkillSnapshot[];
  autostartEnabled: boolean;
  autostartBusy: boolean;
  onToggleAutostart: (next: boolean) => void;
  autoCheckEnabled: boolean;
  onOpenSmartSync: () => void;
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
  onOpenSmartSync,
  busyGlobal,
}) => {
  const actionableRepos = repos.filter(
    (r) => r.health !== "synced" && r.health !== "local_only" && r.health !== "upstream_only"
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
          <div className="brand-sub">双机同步中枢 v0.3.1</div>
        </div>
      </div>

      {/* 傻瓜式一键主入口 */}
      <button
        type="button"
        className="btn btn-primary btn-hero"
        style={{ width: "100%" }}
        disabled={busyGlobal}
        onClick={onOpenSmartSync}
      >
        <Wand2 size={15} />
        <span>一键智能同步全部</span>
      </button>

      <nav className="nav-section" aria-label="功能分区">
        <div className="nav-label">导航</div>
        <button
          type="button"
          className="nav-item"
          data-active={activeView === "workbench"}
          onClick={() => onSelectView("workbench")}
        >
          <span className="nav-item-left">
            <FolderGit2 size={15} />
            <span>工作台总览</span>
          </span>
          <span className="nav-count" data-tone={actionableRepos > 0 ? "ff" : undefined}>
            {actionableRepos > 0 ? `${actionableRepos} 待办` : repos.length}
          </span>
        </button>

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
            {skillUpdateCount > 0 ? `${skillUpdateCount} 可更` : skills.length}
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
            {autoCheckEnabled ? "运行中" : "已关"}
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
            <span>工作区与外观</span>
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
