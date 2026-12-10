import React, { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus, RefreshCw, Terminal, Trash2 } from "lucide-react";
import { api, isTauriRuntime } from "../lib/api";
import { getSystemResolvedLabel } from "../lib/theme";
import type { AppConfig, CliEnvStatus, ThemeChoice } from "../types/repo";
import { SwitchControl } from "./SwitchControl";

interface SettingsPanelProps {
  config: AppConfig;
  theme: ThemeChoice;
  onThemeChange: (next: ThemeChoice) => void;
  autostartEnabled: boolean;
  autostartBusy: boolean;
  onToggleAutostart: (next: boolean) => void;
  onSaveConfig: (next: AppConfig) => Promise<void>;
}

export const SettingsPanel: React.FC<SettingsPanelProps> = ({
  config,
  theme,
  onThemeChange,
  autostartEnabled,
  autostartBusy,
  onToggleAutostart,
  onSaveConfig,
}) => {
  const [manualRoot, setManualRoot] = useState("");
  const [manualSkillRoot, setManualSkillRoot] = useState("");
  const [username, setUsername] = useState(config.githubUsername);
  const [email, setEmail] = useState(config.noreplyEmail);
  const [maxSize, setMaxSize] = useState(config.maxFileSizeMb);
  const [depth, setDepth] = useState(config.maxScanDepth);
  const [customGitPath, setCustomGitPath] = useState(config.customGitPath ?? "");
  const [customGhPath, setCustomGhPath] = useState(config.customGhPath ?? "");
  const [cliStatus, setCliStatus] = useState<CliEnvStatus | null>(null);
  const [checkingCli, setCheckingCli] = useState(false);

  const runCliCheck = async () => {
    if (!isTauriRuntime()) return;
    setCheckingCli(true);
    try {
      const res = await api.checkCliEnvironment();
      setCliStatus(res);
    } catch {
      // ignore
    } finally {
      setCheckingCli(false);
    }
  };

  useEffect(() => {
    void runCliCheck();
  }, []);

  useEffect(() => {
    setUsername(config.githubUsername);
    setEmail(config.noreplyEmail);
    setMaxSize(config.maxFileSizeMb);
    setDepth(config.maxScanDepth);
    setCustomGitPath(config.customGitPath ?? "");
    setCustomGhPath(config.customGhPath ?? "");
  }, [
    config.githubUsername,
    config.noreplyEmail,
    config.maxFileSizeMb,
    config.maxScanDepth,
    config.customGitPath,
    config.customGhPath,
  ]);

  const pickDirectory = async () => {
    if (!isTauriRuntime()) return;
    const selected = await open({ directory: true, multiple: false, title: "选择工作区根目录" });
    if (typeof selected === "string" && selected && !config.workspaceRoots.includes(selected)) {
      await onSaveConfig({ ...config, workspaceRoots: [...config.workspaceRoots, selected] });
    }
  };

  const addManualRoot = async () => {
    const trimmed = manualRoot.trim();
    if (!trimmed || config.workspaceRoots.includes(trimmed)) return;
    setManualRoot("");
    await onSaveConfig({ ...config, workspaceRoots: [...config.workspaceRoots, trimmed] });
  };

  const removeRoot = async (root: string) => {
    await onSaveConfig({
      ...config,
      workspaceRoots: config.workspaceRoots.filter((r) => r !== root),
    });
  };

  const addSkillRoot = async () => {
    const trimmed = manualSkillRoot.trim();
    if (!trimmed || config.skillRoots.includes(trimmed)) return;
    setManualSkillRoot("");
    await onSaveConfig({ ...config, skillRoots: [...config.skillRoots, trimmed] });
  };

  const removeSkillRoot = async (root: string) => {
    await onSaveConfig({
      ...config,
      skillRoots: config.skillRoots.filter((r) => r !== root),
    });
  };

  const saveIdentity = async () => {
    await onSaveConfig({
      ...config,
      githubUsername: username.trim(),
      noreplyEmail: email.trim(),
      maxFileSizeMb: Math.max(1, Number(maxSize) || 50),
      maxScanDepth: Math.max(1, Math.min(6, Number(depth) || 3)),
      customGitPath: customGitPath.trim(),
      customGhPath: customGhPath.trim(),
    });
    await runCliCheck();
  };

  return (
    <div className="content-single" style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      {/* Git 与 GitHub CLI (gh) 运行环境自检 */}
      <div className="panel-card">
        <div className="panel-heading">
          <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <Terminal size={15} />
            <span>Git 与 GitHub CLI (gh) 运行环境自检</span>
          </span>
          <button
            type="button"
            className="btn btn-sm"
            disabled={checkingCli}
            onClick={() => void runCliCheck()}
          >
            <RefreshCw size={12} />
            <span>{checkingCli ? "检测中..." : "重新检测"}</span>
          </button>
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>Git 可执行程序</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              {cliStatus ? `${cliStatus.gitVersion} (${cliStatus.gitPath})` : "等待检测..."}
            </div>
          </div>
          <span
            className="status-badge"
            data-tone={cliStatus?.gitOk ? "synced" : "danger"}
          >
            {cliStatus?.gitOk ? "就绪" : "未就绪"}
          </span>
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>GitHub CLI (gh) 与认证状态</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              {cliStatus
                ? `${cliStatus.ghOk ? `${cliStatus.ghVersion} (${cliStatus.ghPath})` : cliStatus.ghVersion} | ${cliStatus.ghAuthDetail}`
                : "等待检测..."}
            </div>
          </div>
          <span
            className="status-badge"
            data-tone={
              cliStatus?.ghOk && cliStatus?.ghAuthenticated
                ? "synced"
                : cliStatus?.ghOk
                  ? "warn"
                  : "danger"
            }
          >
            {cliStatus?.ghOk && cliStatus?.ghAuthenticated
              ? `已登录 ${cliStatus.ghAccount ?? ""}`
              : cliStatus?.ghOk
                ? "未登录"
                : "未检测到"}
          </span>
        </div>

        <div className="setting-row">
          <div>
            <div>自定义 gh 路径（留空自动探测 Homebrew / Program Files）</div>
          </div>
          <input
            type="text"
            className="text-input"
            style={{ width: 320 }}
            placeholder="/opt/homebrew/bin/gh 或 C:\Program Files\GitHub CLI\gh.exe"
            value={customGhPath}
            onChange={(e) => setCustomGhPath(e.target.value)}
          />
        </div>

        <div className="setting-row">
          <div>
            <div>自定义 git 路径（留空自动探测）</div>
          </div>
          <input
            type="text"
            className="text-input"
            style={{ width: 320 }}
            placeholder="/opt/homebrew/bin/git 或 C:\Program Files\Git\cmd\git.exe"
            value={customGitPath}
            onChange={(e) => setCustomGitPath(e.target.value)}
          />
        </div>

        <div style={{ display: "flex", justifyContent: "flex-end" }}>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => void saveIdentity()}>
            保存路径并重新验证
          </button>
        </div>
      </div>

      {/* 外观与系统集成 */}
      <div className="panel-card">
        <h2 className="panel-heading">外观主题与托盘行为（Apple 设计体系）</h2>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>界面主题</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              默认跟随操作系统浅色/深色设置，也可按需固定主题。
            </div>
          </div>
          <div className="segmented" role="radiogroup" aria-label="界面主题选择">
            <button
              type="button"
              role="radio"
              aria-checked={theme === "system"}
              data-active={theme === "system"}
              onClick={() => onThemeChange("system")}
            >
              跟随系统 ({getSystemResolvedLabel()})
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={theme === "light"}
              data-active={theme === "light"}
              onClick={() => onThemeChange("light")}
            >
              浅色
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={theme === "dark"}
              data-active={theme === "dark"}
              onClick={() => onThemeChange("dark")}
            >
              深色
            </button>
          </div>
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>一键设置开机自启动</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              跨平台支持 Windows 开机启动项与 macOS LaunchAgent。
            </div>
          </div>
          <SwitchControl
            checked={autostartEnabled}
            disabled={autostartBusy}
            ariaLabel="一键设置开机自启动"
            onChange={onToggleAutostart}
          />
        </div>

        <div className="setting-row">
          <div>
            <div style={{ fontWeight: 500 }}>关闭主窗口时最小化至系统托盘</div>
            <div style={{ fontSize: 12, color: "var(--ink-secondary)" }}>
              保持后台定时与资源闲时自动检查继续运行（可在托盘右键彻底退出）。
            </div>
          </div>
          <SwitchControl
            checked={config.minimizeToTrayOnClose}
            ariaLabel="关闭窗口时最小化到托盘"
            onChange={(v) => void onSaveConfig({ ...config, minimizeToTrayOnClose: v })}
          />
        </div>
      </div>

      {/* 工作区根目录 */}
      <div className="panel-card">
        <div className="panel-heading">
          <span>监控工作区根目录</span>
          <button type="button" className="btn btn-sm btn-primary" onClick={() => void pickDirectory()}>
            <FolderPlus size={12} />
            <span>选择文件夹</span>
          </button>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          {config.workspaceRoots.map((root) => (
            <div key={root} className="file-row">
              <span>{root}</span>
              <button
                type="button"
                className="btn btn-sm btn-danger"
                onClick={() => void removeRoot(root)}
                aria-label={`移除目录 ${root}`}
              >
                <Trash2 size={11} />
              </button>
            </div>
          ))}
        </div>

        <div style={{ display: "flex", gap: 8 }}>
          <input
            type="text"
            className="text-input"
            placeholder="或手动输入目录路径（如 D:\workspace 或 ~/workspace）"
            value={manualRoot}
            onChange={(e) => setManualRoot(e.target.value)}
          />
          <button type="button" className="btn btn-sm" onClick={() => void addManualRoot()}>
            添加路径
          </button>
        </div>
      </div>

      {/* 全局 Skill 监控目录 */}
      <div className="panel-card">
        <div className="panel-heading">
          <span>全局 Skill 扫描根目录（支持 Junction / Symlink 穿透）</span>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          {config.skillRoots.map((root) => (
            <div key={root} className="file-row">
              <span>{root}</span>
              <button
                type="button"
                className="btn btn-sm btn-danger"
                onClick={() => void removeSkillRoot(root)}
                aria-label={`移除 Skill 目录 ${root}`}
              >
                <Trash2 size={11} />
              </button>
            </div>
          ))}
        </div>

        <div style={{ display: "flex", gap: 8 }}>
          <input
            type="text"
            className="text-input"
            placeholder="新增 Skill 目录（如 D:\office-tools\dev tool\external-skills 或 ~/external-skills）"
            value={manualSkillRoot}
            onChange={(e) => setManualSkillRoot(e.target.value)}
          />
          <button type="button" className="btn btn-sm" onClick={() => void addSkillRoot()}>
            添加路径
          </button>
        </div>
      </div>

      {/* tech-orator Git 治理策略 */}
      <div className="panel-card">
        <h2 className="panel-heading">tech-orator Git 治理门禁配置</h2>

        <div className="setting-row">
          <div>
            <div>GitHub 账号名（识别自有仓库 vs 第三方只读上游）</div>
          </div>
          <input
            type="text"
            className="text-input"
            style={{ width: 280 }}
            value={username}
            onChange={(e) => setUsername(e.target.value)}
          />
        </div>

        <div className="setting-row">
          <div>
            <div>GitHub 匿名提交邮箱（*@users.noreply.github.com）</div>
          </div>
          <input
            type="text"
            className="text-input"
            style={{ width: 340 }}
            value={email}
            onChange={(e) => setEmail(e.target.value)}
          />
        </div>

        <div className="setting-row">
          <div>大文件推送拦截阈值（MB）</div>
          <input
            type="number"
            min={5}
            max={95}
            className="text-input"
            style={{ width: 100 }}
            value={maxSize}
            onChange={(e) => setMaxSize(Number(e.target.value))}
          />
        </div>

        <div className="setting-row">
          <div>目录递归扫描最大深度</div>
          <input
            type="number"
            min={1}
            max={6}
            className="text-input"
            style={{ width: 100 }}
            value={depth}
            onChange={(e) => setDepth(Number(e.target.value))}
          />
        </div>

        <div style={{ display: "flex", justifyContent: "flex-end" }}>
          <button type="button" className="btn btn-primary" onClick={() => void saveIdentity()}>
            保存治理配置
          </button>
        </div>
      </div>
    </div>
  );
};
