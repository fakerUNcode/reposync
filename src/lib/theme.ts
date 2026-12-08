import type { ThemeChoice } from "../types/repo";

const STORAGE_KEY = "color-scheme";

/**
 * 读取当前持久化主题配置（无存储值表示跟随系统）
 */
export function getStoredTheme(): ThemeChoice {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw === "light" || raw === "dark") {
      return raw;
    }
  } catch {
    // 忽略受限环境存储异常
  }
  return "system";
}

/**
 * 应用主题覆盖至 <meta name="color-scheme"> 并同步 localStorage
 * 严格遵循 modern-web-guidance (dark-mode-toggle):
 * 切回 system 时移除 localStorage 条目并恢复 meta="light dark"。
 */
export function applyTheme(choice: ThemeChoice): void {
  const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  if (choice === "system") {
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch {
      // ignore
    }
    if (meta) meta.content = "light dark";
  } else {
    try {
      localStorage.setItem(STORAGE_KEY, choice);
    } catch {
      // ignore
    }
    if (meta) meta.content = choice;
  }
}

export function getSystemResolvedLabel(): string {
  if (typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: dark)").matches) {
    return "当前深色";
  }
  return "当前浅色";
}
