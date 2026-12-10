import React, { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { RefreshCw, Wand2 } from "lucide-react";
import { AutoCheckPanel } from "./components/AutoCheckPanel";
import { DryRunDialog, type SyncModalMode } from "./components/DryRunDialog";
import { RepoInspector } from "./components/RepoInspector";
import { RepoList } from "./components/RepoList";
import { SettingsPanel } from "./components/SettingsPanel";
import { Sidebar, type ActiveView } from "./components/Sidebar";
import { SkillsPanel } from "./components/SkillsPanel";
import { api, isTauriRuntime } from "./lib/api";
import { applyTheme, getStoredTheme } from "./lib/theme";
import type {
  ActionResult,
  AppConfig,
  AutoCheckEvent,
  RepoSnapshot,
  SkillSnapshot,
  SkillUpdateReport,
  SyncPlanItem,
  SystemMetrics,
  ThemeChoice,
} from "./types/repo";

const FALLBACK_CONFIG: AppConfig = {
  workspaceRoots: ["D:\\workspace"],
  skillRoots: [
    "C:\\Users\\starl\\.gemini\\config\\skills",
    "D:\\office-tools\\dev tool\\external-skills",
  ],
  maxScanDepth: 3,
  ignoredRepoPaths: [],
  githubUsername: "fakerUNcode",
  noreplyEmail: "162013739+fakerUNcode@users.noreply.github.com",
  maxFileSizeMb: 50,
  minimizeToTrayOnClose: true,
  customGitPath: "",
  customGhPath: "",
  autoCheck: {
    enabled: true,
    scheduledEnabled: true,
    scheduledTimes: ["09:00", "12:30", "18:30", "22:00"],
    intervalEnabled: true,
    intervalMinutes: 30,
    idleEnabled: true,
    idleMaxCpuPercent: 25,
    idleMinUserIdleMinutes: 5,
    idleCooldownMinutes: 20,
    notifyOnChanges: true,
    autoFastForwardClean: false,
    includeSkills: true,
  },
};

export const App: React.FC = () => {
  const [activeView, setActiveView] = useState<ActiveView>("workbench");
  const [config, setConfig] = useState<AppConfig>(FALLBACK_CONFIG);
  const [repos, setRepos] = useState<RepoSnapshot[]>([]);
  const [skills, setSkills] = useState<SkillSnapshot[]>([]);
  const [skillReports, setSkillReports] = useState<SkillUpdateReport[]>([]);
  const [skillsBusy, setSkillsBusy] = useState(false);
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [scanning, setScanning] = useState(false);
  const [busyRepoPath, setBusyRepoPath] = useState<string | null>(null);
  const [autostartEnabled, setAutostartEnabled] = useState(false);
  const [autostartBusy, setAutostartBusy] = useState(false);
  const [metrics, setMetrics] = useState<SystemMetrics | null>(null);
  const [theme, setTheme] = useState<ThemeChoice>(() => getStoredTheme());
  const [toast, setToast] = useState<{ ok: boolean; text: string; id: number } | null>(null);

  const [dryRunOpen, setDryRunOpen] = useState(false);
  const [dryRunMode, setDryRunMode] = useState<SyncModalMode>("smart");
  const [dryRunItems, setDryRunItems] = useState<SyncPlanItem[]>([]);
  const [dryRunExecuting, setDryRunExecuting] = useState(false);

  const showToast = useCallback((ok: boolean, text: string) => {
    setToast({ ok, text, id: Date.now() });
  }, []);

  // 成功提示 5 秒后自动优雅收起，避免长期遮挡底部按钮；报错提示保持至手动确认
  useEffect(() => {
    if (!toast || !toast.ok) return;
    const t = window.setTimeout(() => {
      setToast((cur) => (cur && cur.id === toast.id ? null : cur));
    }, 5000);
    return () => window.clearTimeout(t);
  }, [toast]);

  const refreshMetrics = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const m = await api.getSystemMetrics();
      setMetrics(m);
    } catch {
      // ignore
    }
  }, []);

  const scanWorkspace = useCallback(
    async (doFetch: boolean) => {
      if (!isTauriRuntime()) {
        showToast(false, "当前处于纯浏览器预览模式，请通过 Tauri 桌面端运行以访问本地 Git 仓库。");
        return;
      }
      setScanning(true);
      try {
        const list = await api.scanAllRepos(doFetch);
        setRepos(list);
        setSelectedPath((prev) =>
          prev && list.some((r) => r.path === prev) ? prev : (list[0]?.path ?? null)
        );
        if (doFetch) {
          showToast(true, `已完成全部 ${list.length} 个仓库的远程 fetch 与状态体检`);
        }
      } catch (e) {
        showToast(false, `扫描失败: ${String(e)}`);
      } finally {
        setScanning(false);
      }
    },
    [showToast]
  );

  const scanSkills = useCallback(
    async (doFetch: boolean) => {
      if (!isTauriRuntime()) return;
      setSkillsBusy(true);
      try {
        const list = await api.scanGlobalSkills(doFetch);
        setSkills(list);
        if (doFetch) {
          const updatable = list.filter((s) => s.status === "update_available").length;
          showToast(true, `已检查 ${list.length} 组全局 Skill，发现 ${updatable} 组可更新`);
        }
      } catch (e) {
        showToast(false, `检查全局 Skill 失败: ${String(e)}`);
      } finally {
        setSkillsBusy(false);
      }
    },
    [showToast]
  );

  const openDryRun = useCallback(
    async (mode: SyncModalMode) => {
      if (!isTauriRuntime()) return;
      setScanning(true);
      try {
        const plan = await api.planSyncMode(mode);
        setDryRunMode(mode);
        setDryRunItems(plan);
        setDryRunOpen(true);
      } catch (e) {
        showToast(false, `生成同步计划失败: ${String(e)}`);
      } finally {
        setScanning(false);
      }
    },
    [showToast]
  );

  const handleUpdateSingleSkill = async (skill: SkillSnapshot) => {
    if (!isTauriRuntime() || !skill.repoRoot) return;
    setSkillsBusy(true);
    try {
      const rep = await api.updateSingleSkill(
        skill.repoRoot,
        skill.skillNames,
        false,
        skill.linkedWorkspaceRepo
      );
      setSkillReports([rep]);
      showToast(rep.status !== "error", `${skill.skillNames.join(", ")}：${rep.detail}`);
      await Promise.all([scanSkills(false), scanWorkspace(false)]);
    } catch (e) {
      showToast(false, `更新 Skill 失败: ${String(e)}`);
    } finally {
      setSkillsBusy(false);
    }
  };

  const handleUpdateAllSkills = async (dryRun: boolean) => {
    if (!isTauriRuntime()) return;
    setSkillsBusy(true);
    try {
      const reports = await api.updateAllSkills(dryRun);
      setSkillReports(reports);
      const errCount = reports.filter((r) => r.status === "error").length;
      const updatedCount = reports.filter((r) => r.status === "updated").length;
      showToast(
        errCount === 0,
        dryRun
          ? `Dry-Run 预览：共扫描 ${reports.length} 个 Git 托管 Skill 仓库`
          : `全局 Skill 更新完成：更新 ${updatedCount} 个，异常 ${errCount} 个`
      );
      await Promise.all([scanSkills(false), scanWorkspace(false)]);
    } catch (e) {
      showToast(false, `批量更新 Skill 失败: ${String(e)}`);
    } finally {
      setSkillsBusy(false);
    }
  };

  // 初始化配置、开机自启状态与首次扫描
  useEffect(() => {
    const boot = async () => {
      if (!isTauriRuntime()) return;
      try {
        const [cfg, auto] = await Promise.all([api.getConfig(), api.getAutostartEnabled()]);
        setConfig(cfg);
        setAutostartEnabled(auto);
        await Promise.all([scanWorkspace(false), scanSkills(false), refreshMetrics()]);
      } catch (e) {
        showToast(false, `初始化失败: ${String(e)}`);
      }
    };
    void boot();
  }, [scanWorkspace, scanSkills, refreshMetrics, showToast]);

  // 窗口重新获得焦点（1.5 秒防抖）及窗口可见时每 6 秒执行一次纯本地无网络状态同步
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let lastLocalRefresh = 0;
    let inFlight = false;

    const silentLocalRefresh = (minGapMs: number) => {
      const now = Date.now();
      if (inFlight || now - lastLocalRefresh < minGapMs) return;
      if (document.visibilityState === "hidden") return;
      inFlight = true;
      lastLocalRefresh = now;
      void Promise.all([api.scanAllRepos(false), api.scanGlobalSkills(false)])
        .then(([repoList, skillList]) => {
          setRepos(repoList);
          setSkills(skillList);
        })
        .catch(() => {})
        .finally(() => {
          inFlight = false;
        });
    };

    const onFocus = () => silentLocalRefresh(1500);
    const onVis = () => {
      if (document.visibilityState === "visible") silentLocalRefresh(1500);
    };
    const timer = window.setInterval(() => silentLocalRefresh(5500), 6000);

    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVis);
    };
  }, []);

  // 监听跨标签/窗口的主题同步事件
  useEffect(() => {
    const onStorage = (e: StorageEvent) => {
      if (e.key === "color-scheme") {
        const next = getStoredTheme();
        setTheme(next);
        applyTheme(next);
      }
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  // 监听来自 Tauri 后台调度器与系统托盘菜单的事件
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const unlisteners: Array<() => void> = [];

    void listen<AutoCheckEvent>("reposync://auto-check-complete", (ev) => {
      setRepos(ev.payload.snapshots);
      if (ev.payload.skills && ev.payload.skills.length > 0) {
        setSkills(ev.payload.skills);
      }
      showToast(
        true,
        `${ev.payload.trigger}完成：待拉取 ${ev.payload.needPullCount}，待推送 ${ev.payload.needPushCount}，需处理 ${ev.payload.conflictCount}，Skill 可更新 ${ev.payload.skillUpdatesCount ?? 0}`
      );
      void refreshMetrics();
    }).then((u) => unlisteners.push(u));

    void listen<boolean>("reposync://autostart-changed", (ev) => {
      setAutostartEnabled(ev.payload);
      showToast(true, ev.payload ? "已开启开机自动启动" : "已取消开机自动启动");
    }).then((u) => unlisteners.push(u));

    void listen<string>("reposync://tray-action", (ev) => {
      if (ev.payload === "smart_sync") {
        setActiveView("workbench");
        void openDryRun("smart");
      } else if (ev.payload === "scan_all") {
        void Promise.all([scanWorkspace(true), scanSkills(true)]);
      } else if (ev.payload === "scan_skills") {
        setActiveView("skills");
        void scanSkills(true);
      } else if (ev.payload === "arrive_sync") {
        setActiveView("workbench");
        void openDryRun("arrive");
      }
    }).then((u) => unlisteners.push(u));

    return () => {
      unlisteners.forEach((fn) => fn());
    };
  }, [openDryRun, refreshMetrics, scanWorkspace, scanSkills, showToast]);

  const handleThemeChange = (next: ThemeChoice) => {
    setTheme(next);
    applyTheme(next);
  };

  const handleToggleAutostart = async (next: boolean) => {
    if (!isTauriRuntime()) {
      setAutostartEnabled(next);
      return;
    }
    setAutostartBusy(true);
    try {
      const actual = await api.setAutostartEnabled(next);
      setAutostartEnabled(actual);
      showToast(true, actual ? "已一键开启开机自动启动（托盘静默运行）" : "已取消开机自动启动");
    } catch (e) {
      showToast(false, String(e));
    } finally {
      setAutostartBusy(false);
    }
  };

  const handleSaveConfig = async (next: AppConfig) => {
    setConfig(next);
    if (!isTauriRuntime()) return;
    try {
      const saved = await api.updateConfig(next);
      setConfig(saved);
      showToast(true, "配置已保存并立即生效");
    } catch (e) {
      showToast(false, `保存配置失败: ${String(e)}`);
    }
  };

  const runRepoAction = async (
    repoPath: string,
    label: string,
    fn: () => Promise<ActionResult>
  ) => {
    setBusyRepoPath(repoPath);
    try {
      const res = await fn();
      showToast(res.ok, `${label}：${res.message}`);
    } catch (e) {
      showToast(false, `${label}异常: ${String(e)}`);
    } finally {
      try {
        const updated = await api.inspectSingleRepo(repoPath, false);
        setRepos((prev) => prev.map((r) => (r.path === repoPath ? updated : r)));
      } catch {
        // ignore
      }
      setBusyRepoPath(null);
    }
  };

  const confirmSmartSync = async (messagesByPath: Record<string, string>) => {
    setDryRunExecuting(true);
    try {
      const targets = dryRunItems.filter((i) => i.safe);
      let okCount = 0;
      let failCount = 0;
      const failDetails: string[] = [];

      for (const item of targets) {
        if (item.category === "pull") {
          const r = await api.gitPullFf(item.repoPath);
          if (r.ok) okCount += 1;
          else {
            failCount += 1;
            failDetails.push(`${item.repoName}: ${r.message}`);
          }
        } else if (item.category === "align") {
          const repoObj = repos.find((x) => x.path === item.repoPath);
          const r = await api.gitAlignPreCommit(
            item.repoPath,
            repoObj ? repoObj.guardrails.isOwnedRemote : true
          );
          if (r.ok) okCount += 1;
          else {
            failCount += 1;
            failDetails.push(`${item.repoName}: ${r.message}`);
          }
        } else if (item.category === "push") {
          const msg =
            messagesByPath[item.repoPath]?.trim() ||
            item.suggestedCommitMessage ||
            `chore(sync): update ${item.repoName}`;
          const r = await api.gitGovernedPushMerge(item.repoPath, msg);
          if (r.ok) okCount += 1;
          else {
            failCount += 1;
            failDetails.push(`${item.repoName}: ${r.message}`);
          }
        } else if (item.category === "skill") {
          const skObj = skills.find((s) => s.repoRoot === item.repoPath);
          const rep = await api.updateSingleSkill(
            item.repoPath,
            skObj?.skillNames ?? [item.repoName],
            false,
            skObj?.linkedWorkspaceRepo
          );
          if (rep.status !== "error") okCount += 1;
          else {
            failCount += 1;
            failDetails.push(`${item.repoName}: ${rep.detail}`);
          }
        }
      }

      setDryRunOpen(false);
      await Promise.all([scanWorkspace(false), scanSkills(false)]);
      showToast(
        failCount === 0,
        failCount === 0
          ? `一键智能同步全部完成：已成功处理 ${okCount} 项！`
          : `智能同步完成：成功 ${okCount} 项，失败 ${failCount} 项（${failDetails[0] ?? ""}）`
      );
    } catch (e) {
      showToast(false, `一键智能同步异常: ${String(e)}`);
    } finally {
      setDryRunExecuting(false);
    }
  };

  const confirmArrive = async () => {
    setDryRunExecuting(true);
    try {
      const results = await api.executeArriveBatch();
      const okCount = results.filter((r) => r.ok).length;
      const failCount = results.length - okCount;
      showToast(
        failCount === 0,
        `安全快进与对齐完成：成功 ${okCount} 项，失败 ${failCount} 项`
      );
      setDryRunOpen(false);
      await scanWorkspace(false);
    } catch (e) {
      showToast(false, `批量同步失败: ${String(e)}`);
    } finally {
      setDryRunExecuting(false);
    }
  };

  const confirmLeave = async (messagesByPath: Record<string, string>) => {
    setDryRunExecuting(true);
    try {
      const targets = dryRunItems.filter((i) => i.safe);
      let okCount = 0;
      let failCount = 0;
      for (const t of targets) {
        const msg =
          messagesByPath[t.repoPath]?.trim() ||
          t.suggestedCommitMessage ||
          `chore(sync): update ${t.repoName}`;
        const res = await api.gitGovernedPushMerge(t.repoPath, msg);
        if (res.ok) okCount += 1;
        else failCount += 1;
      }
      showToast(
        failCount === 0,
        `规范上云完成：成功 ${okCount} 个，失败 ${failCount} 个`
      );
      setDryRunOpen(false);
      await scanWorkspace(false);
    } catch (e) {
      showToast(false, `批量推送失败: ${String(e)}`);
    } finally {
      setDryRunExecuting(false);
    }
  };

  const selectedRepo = useMemo(
    () => repos.find((r) => r.path === selectedPath) ?? null,
    [repos, selectedPath]
  );

  const headerTitle: Record<ActiveView, string> = {
    workbench: "双机工作台总览",
    skills: "全局 Skill 仓库管理与一键更新",
    auto_check: "自动检查机制（定时 / 间隔 / 电脑资源闲时）",
    settings: "工作区、治理规则与外观",
  };

  const busyGlobal = scanning || dryRunExecuting || skillsBusy;

  return (
    <div className="app-shell">
      <Sidebar
        activeView={activeView}
        onSelectView={setActiveView}
        repos={repos}
        skills={skills}
        autostartEnabled={autostartEnabled}
        autostartBusy={autostartBusy}
        onToggleAutostart={(v) => void handleToggleAutostart(v)}
        autoCheckEnabled={config.autoCheck.enabled}
        onOpenSmartSync={() => void openDryRun("smart")}
        busyGlobal={busyGlobal}
      />

      <main className="main-area">
        <header className="floating-topbar">
          <div className="topbar-title-group">
            <h1 className="topbar-title">{headerTitle[activeView]}</h1>
            <div
              className="topbar-sub"
              title={`监控目录 ${config.workspaceRoots.join(" , ")} | 治理模式 pre-commit → PR Squash & Merge`}
            >
              监控目录 {config.workspaceRoots.join(" , ")} | pre-commit → PR Squash &amp; Merge
            </div>
          </div>

          <div className="topbar-actions">
            <button
              type="button"
              className="btn"
              disabled={busyGlobal}
              onClick={() => void Promise.all([scanWorkspace(true), scanSkills(true)])}
            >
              <RefreshCw size={14} />
              <span>{scanning ? "正在联网体检..." : "刷新全部远程状态"}</span>
            </button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={busyGlobal}
              onClick={() => void openDryRun("smart")}
            >
              <Wand2 size={14} />
              <span>一键智能同步</span>
            </button>
          </div>
        </header>

        {activeView === "workbench" && (
          <div className="content-split">
            <RepoList
              repos={repos}
              skills={skills}
              selectedPath={selectedPath}
              searchQuery={searchQuery}
              onSearchChange={setSearchQuery}
              onSelectRepo={setSelectedPath}
              busyGlobal={busyGlobal}
              busyRepoPath={busyRepoPath}
              onOpenSmartSync={() => void openDryRun("smart")}
              onOpenArriveDryRun={() => void openDryRun("arrive")}
              onOpenLeaveDryRun={() => void openDryRun("leave")}
              onQuickFetch={(r) =>
                void runRepoAction(r.path, `Fetch ${r.name}`, () => api.gitFetch(r.path))
              }
              onQuickPullFf={(r) =>
                void runRepoAction(r.path, `快进拉取 ${r.name}`, () => api.gitPullFf(r.path))
              }
              onQuickAlignPreCommit={(r) =>
                void runRepoAction(r.path, `双端对齐 ${r.name} pre-commit`, () =>
                  api.gitAlignPreCommit(r.path, r.guardrails.isOwnedRemote)
                )
              }
              onQuickGovernedPush={(r) =>
                void runRepoAction(r.path, `规范上云 ${r.name}`, () =>
                  api.gitGovernedPushMerge(
                    r.path,
                    `chore(${r.name}): sync ${r.dirtyFiles.length || 1} local change(s)`
                  )
                )
              }
              onQuickInstallGuardrails={(r) =>
                void runRepoAction(r.path, `安装治理钩子 ${r.name}`, () =>
                  api.gitInstallGuardrails(r.path)
                )
              }
            />

            <RepoInspector
              repo={selectedRepo}
              busy={busyRepoPath !== null && busyRepoPath === selectedRepo?.path}
              onRunAction={(label, fn) =>
                selectedRepo ? runRepoAction(selectedRepo.path, label, fn) : Promise.resolve()
              }
            />
          </div>
        )}

        {activeView === "skills" && (
          <SkillsPanel
            skills={skills}
            skillRoots={config.skillRoots}
            busy={skillsBusy}
            lastReports={skillReports}
            onScanSkills={scanSkills}
            onUpdateSingle={handleUpdateSingleSkill}
            onUpdateAll={handleUpdateAllSkills}
          />
        )}

        {activeView === "auto_check" && (
          <AutoCheckPanel
            config={config}
            metrics={metrics}
            autostartEnabled={autostartEnabled}
            autostartBusy={autostartBusy}
            onToggleAutostart={(v) => void handleToggleAutostart(v)}
            onSaveConfig={handleSaveConfig}
            onRefreshMetrics={() => void refreshMetrics()}
          />
        )}

        {activeView === "settings" && (
          <SettingsPanel
            config={config}
            theme={theme}
            onThemeChange={handleThemeChange}
            autostartEnabled={autostartEnabled}
            autostartBusy={autostartBusy}
            onToggleAutostart={(v) => void handleToggleAutostart(v)}
            onSaveConfig={handleSaveConfig}
          />
        )}
      </main>

      <DryRunDialog
        open={dryRunOpen}
        mode={dryRunMode}
        items={dryRunItems}
        executing={dryRunExecuting}
        onClose={() => setDryRunOpen(false)}
        onConfirmSmart={confirmSmartSync}
        onConfirmArrive={confirmArrive}
        onConfirmLeave={confirmLeave}
      />

      {toast && (
        <div
          className="toast-banner"
          role="status"
          aria-live="polite"
          style={{
            borderColor: toast.ok ? "var(--status-synced)" : "var(--status-danger)",
          }}
        >
          <span>{toast.text}</span>
          <button
            type="button"
            className="btn btn-sm btn-subtle"
            onClick={() => setToast(null)}
          >
            知道了
          </button>
        </div>
      )}
    </div>
  );
};

export default App;
