import {
  LEGACY_THEME_KEY,
  SETTINGS_STORAGE_KEY,
  type ThemeSetting,
} from "../lib/settings";

export type BootstrapTheme = "light" | "dark";

interface ReadableStorage {
  getItem(key: string): string | null;
}

function getStorage(): ReadableStorage | null {
  if (typeof window === "undefined") {
    return null;
  }

  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

function readItem(storage: ReadableStorage | null, key: string): string | null {
  try {
    return storage?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

function systemTheme(prefersDark: boolean): BootstrapTheme {
  return prefersDark ? "dark" : "light";
}

function systemPrefersDark(): boolean {
  try {
    return (
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-color-scheme: dark)").matches
    );
  } catch {
    return false;
  }
}

/**
 * 首屏预渲染主题：与 `index.html` 内联脚本保持同一顺序。
 *
 * 1. `zx.settings.theme`（`system` 表示跟随系统）
 * 2. 旧键 `zx.theme`
 * 3. 系统偏好
 *
 * 任何 localStorage / JSON 读取失败都降级到下一步。内联脚本无法 import，
 * 因此 `index.html` 里有一份等价拷贝；修改这里时必须同步。
 */
export function resolveBootstrapTheme(
  storage: ReadableStorage | null = getStorage(),
  prefersDark: boolean = systemPrefersDark(),
): BootstrapTheme {
  const rawSettings = readItem(storage, SETTINGS_STORAGE_KEY);
  if (rawSettings !== null) {
    try {
      const parsed: unknown = JSON.parse(rawSettings);
      if (typeof parsed === "object" && parsed !== null && "theme" in parsed) {
        const theme = (parsed as { theme?: unknown }).theme;
        if (
          theme === "system" ||
          theme === "light" ||
          theme === "dark"
        ) {
          const setting: ThemeSetting = theme;
          return setting === "system" ? systemTheme(prefersDark) : setting;
        }
      }
    } catch {
      // 损坏的设置 JSON 继续尝试旧键。
    }
  }

  const legacy = readItem(storage, LEGACY_THEME_KEY);
  if (legacy === "system") {
    return systemTheme(prefersDark);
  }
  if (legacy === "light" || legacy === "dark") {
    return legacy;
  }

  return systemTheme(prefersDark);
}
