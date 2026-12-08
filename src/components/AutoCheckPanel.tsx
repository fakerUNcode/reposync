import React, { useState } from "react";
import { Clock, Cpu, Plus, RefreshCw, Timer, Zap } from "lucide-react";
import type { AppConfig, SystemMetrics } from "../types/repo";
import { SwitchControl } from "./SwitchControl";

interface AutoCheckPanelProps {
  config: AppConfig;
  metrics: SystemMetrics | null;
  autostartEnabled: boolean;
  autostartBusy: boolean;
  onToggleAutostart: (next: boolean) => void;
  onSaveConfig: (next: AppConfig) => Promise<void>;
  onRefreshMetrics: () => void;
}

export const AutoCheckPanel: React.FC<AutoCheckPanelProps> = ({
  config,
  metrics,
  autostartEnabled,
  autostartBusy,
  onToggleAutostart,
  onSaveConfig,
  onRefreshMetrics,
}) => {
  const [newTime, setNewTime] = useState("21:00");
  const ac = config.autoCheck;

  const patchAutoCheck = (patch: Partial<AppConfig["autoCheck"]>) => {
    void onSaveConfig({
      ...config,
      autoCheck: { ...ac, ...patch },
    });
  };

  const addTimePoint = () => {
    const t = newTime.trim();
    if (!/^\d{2}:\d{2}$/.test(t)) return;
    if (ac.scheduledTimes.includes(t)) return;
    const nextTimes = [...ac.scheduledTimes, t].sort();
    patchAutoCheck({ scheduledTimes: nextTimes });
  };

  const removeTimePoint = (t: string) => {
    patchAutoCheck({ scheduledTimes: ac.scheduledTimes.filter((x) => x !== t) });
  };

  const idleMins = metrics ? Math.floor(metrics.userIdleSeconds / 60) : 0;
  const idleRemSecs = metrics ? metrics.userIdleSeconds % 60 : 0;

  return (
    <div className="content-single" style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      {/* 系统资源实时状态 */}
      <div className="metrics-grid">
        <div className="metric-box">
          <div className="metric-label">当前 CPU 占用率</div>
          <div className="metric-value">
            {metrics ? `${metrics.cpuUsagePercent.toFixed(1)}%` : "--"}
          </div>
        </div>
        <div className="metric-box">
          <div className="metric-label">键鼠空闲时长</div>
          <div className="metric-value">
            {metrics ? `${idleMins}m ${idleRemSecs}s` : "--"}
          </div>
        </div>
        <div className="metric-box">
          <div className="metric-label">上次自动检查</div>
          <div className="metric-value" style={{ fontSize: 14, marginTop: 8 }}>
            {metrics?.lastAutoCheckAt ?? "尚未触发"}
          </div>
          {metrics?.lastAutoCheckTrigger && (
            <div className="metric-label" style={{ marginTop: 2 }}>
              {metrics.lastAutoCheckTrigger}
            </div>
          )}
        </div>
      </div>

      {/* 开机自启动与自动检查总控 */}
      <div className="panel-card">
        <h2 className="panel-heading">
          <span>常驻托盘与一键开机自启动</span>
          <button type="button" className="btn btn-sm" onClick={onRefreshMetrics}>
            <RefreshCw size={12} />
            <span>刷新系统指标</span>
          </button>
        </h2>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>开机自动启动（Windows 注册表 / macOS LaunchAgent）</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              开启后系统登录时自动在托盘静默运行，随时后台守护双机仓库状态；关闭即立即移除自启项。
            </div>
          </div>
          <SwitchControl
            checked={autostartEnabled}
            disabled={autostartBusy}
            ariaLabel="一键开启或取消开机自启动"
            onChange={onToggleAutostart}
          />
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>启用后台自动检查总开关</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              静默执行 git fetch --all --prune，不修改任何工作区代码。
            </div>
          </div>
          <SwitchControl
            checked={ac.enabled}
            ariaLabel="启用后台自动检查"
            onChange={(v) => patchAutoCheck({ enabled: v })}
          />
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>发现远程更新或待推送修改时发送系统通知</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              切换电脑后第一时间通过系统原生通知提醒可拉取或遗漏推送的仓库。
            </div>
          </div>
          <SwitchControl
            checked={ac.notifyOnChanges}
            ariaLabel="启用系统桌面通知"
            onChange={(v) => patchAutoCheck({ notifyOnChanges: v })}
          />
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>自动检查时一并检查全局 Skill 更新</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              同时扫描 ~/.gemini/config/skills 与外置 Skill 仓库是否有上游新版本。
            </div>
          </div>
          <SwitchControl
            checked={ac.includeSkills}
            ariaLabel="自动检查时检查全局 Skill 更新"
            onChange={(v) => patchAutoCheck({ includeSkills: v })}
          />
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>自动快进完全干净的落后仓库（谨慎开启）</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              仅当工作区零改动且满足 --ff-only 时自动拉取；默认关闭（仅通知，由你一键确认）。
            </div>
          </div>
          <SwitchControl
            checked={ac.autoFastForwardClean}
            ariaLabel="自动快进干净仓库"
            onChange={(v) => patchAutoCheck({ autoFastForwardClean: v })}
          />
        </div>
      </div>

      {/* 策略 1：定时检查 */}
      <div className="panel-card">
        <div className="panel-heading">
          <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <Clock size={15} />
            <span>1. 定时检查（每日固定时间点）</span>
          </span>
          <SwitchControl
            checked={ac.scheduledEnabled}
            disabled={!ac.enabled}
            ariaLabel="开启定时检查"
            onChange={(v) => patchAutoCheck({ scheduledEnabled: v })}
          />
        </div>
        <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
          适合上下班切换 Windows 与 macOS 前后自动盘点，每个时间点当天仅触发一次。
        </div>
        <div className="schedule-chip-list">
          {ac.scheduledTimes.map((t) => (
            <span key={t} className="schedule-chip">
              <span>{t}</span>
              <button
                type="button"
                aria-label={`移除时间点 ${t}`}
                onClick={() => removeTimePoint(t)}
              >
                ×
              </button>
            </span>
          ))}
        </div>
        <div style={{ display: "flex", gap: 8, alignItems: "center", maxWidth: 280 }}>
          <input
            type="time"
            className="text-input"
            value={newTime}
            onChange={(e) => setNewTime(e.target.value)}
            aria-label="新增定时检查时间"
          />
          <button type="button" className="btn btn-sm" onClick={addTimePoint}>
            <Plus size={12} />
            <span>添加时间点</span>
          </button>
        </div>
      </div>

      {/* 策略 2：隔段时间自动检查 */}
      <div className="panel-card">
        <div className="panel-heading">
          <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <Timer size={15} />
            <span>2. 隔段时间自动检查（固定周期）</span>
          </span>
          <SwitchControl
            checked={ac.intervalEnabled}
            disabled={!ac.enabled}
            ariaLabel="开启隔段时间自动检查"
            onChange={(v) => patchAutoCheck({ intervalEnabled: v })}
          />
        </div>
        <div className="setting-row">
          <div>
            <div>检查间隔（分钟）</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              每隔设定分钟数后台自动 fetch 全部工作区仓库。
            </div>
          </div>
          <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
            {[15, 30, 60, 120].map((m) => (
              <button
                key={m}
                type="button"
                className={ac.intervalMinutes === m ? "btn btn-sm btn-primary" : "btn btn-sm"}
                onClick={() => patchAutoCheck({ intervalMinutes: m })}
              >
                {m} 分钟
              </button>
            ))}
            <input
              type="number"
              min={5}
              max={1440}
              className="text-input"
              style={{ width: 82 }}
              value={ac.intervalMinutes}
              onChange={(e) =>
                patchAutoCheck({ intervalMinutes: Math.max(5, Number(e.target.value) || 30) })
              }
              aria-label="自定义间隔分钟数"
            />
          </div>
        </div>
      </div>

      {/* 策略 3：电脑资源闲时自动检查 */}
      <div className="panel-card">
        <div className="panel-heading">
          <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <Cpu size={15} />
            <span>3. 电脑资源闲时自动检查（零打扰）</span>
          </span>
          <SwitchControl
            checked={ac.idleEnabled}
            disabled={!ac.enabled}
            ariaLabel="开启电脑资源闲时自动检查"
            onChange={(v) => patchAutoCheck({ idleEnabled: v })}
          />
        </div>
        <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
          仅当本机 CPU 占用低于阈值且键鼠无操作空闲超过设定时长时才静默同步，绝不抢占编译、训练或办公性能。
        </div>

        <div className="setting-row">
          <div>CPU 占用率阈值上限（%）</div>
          <input
            type="number"
            min={5}
            max={90}
            className="text-input"
            style={{ width: 96 }}
            value={ac.idleMaxCpuPercent}
            onChange={(e) =>
              patchAutoCheck({ idleMaxCpuPercent: Math.max(5, Math.min(90, Number(e.target.value) || 25)) })
            }
          />
        </div>

        <div className="setting-row">
          <div>用户键鼠无操作空闲时长（分钟）</div>
          <input
            type="number"
            min={1}
            max={120}
            className="text-input"
            style={{ width: 96 }}
            value={ac.idleMinUserIdleMinutes}
            onChange={(e) =>
              patchAutoCheck({
                idleMinUserIdleMinutes: Math.max(1, Number(e.target.value) || 5),
              })
            }
          />
        </div>

        <div className="setting-row">
          <div>闲时检查最短冷却间隔（分钟）</div>
          <input
            type="number"
            min={5}
            max={240}
            className="text-input"
            style={{ width: 96 }}
            value={ac.idleCooldownMinutes}
            onChange={(e) =>
              patchAutoCheck({
                idleCooldownMinutes: Math.max(5, Number(e.target.value) || 20),
              })
            }
          />
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12, color: "var(--ink-secondary)" }}>
          <Zap size={13} />
          <span>
            当前空闲判定：{metrics?.isSystemIdleForSync ? "已满足闲时条件" : "活跃或高负载中（暂不抢占资源）"}
          </span>
        </div>
      </div>
    </div>
  );
};
