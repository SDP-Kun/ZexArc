/** 目录层级视图模式；`tree` 带侧栏，`browser` 用面包屑单栏导航。 */
export const VIEW_MODES = ["tree", "browser"] as const;
export type ViewMode = (typeof VIEW_MODES)[number];

export const VIEW_MODE_STORAGE_KEY = "zx.viewMode";
export const DEFAULT_VIEW_MODE: ViewMode = "tree";

export function isViewMode(value: unknown): value is ViewMode {
  return (
    typeof value === "string" && (VIEW_MODES as readonly string[]).includes(value)
  );
}

/** 读取持久化的视图模式；无值或值非法时回退到树形视图。 */
export function readViewMode(): ViewMode {
  if (typeof window === "undefined") {
    return DEFAULT_VIEW_MODE;
  }

  try {
    const stored = window.localStorage.getItem(VIEW_MODE_STORAGE_KEY);
    return isViewMode(stored) ? stored : DEFAULT_VIEW_MODE;
  } catch {
    return DEFAULT_VIEW_MODE;
  }
}

/** 写入视图模式；隐私模式下 localStorage 不可用时静默忽略。 */
export function persistViewMode(mode: ViewMode): void {
  if (typeof window === "undefined") {
    return;
  }

  try {
    window.localStorage.setItem(VIEW_MODE_STORAGE_KEY, mode);
  } catch {
    // 写不进去也不影响本次会话。
  }
}
