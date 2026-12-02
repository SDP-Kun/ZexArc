import { readSettings } from "./settings";

/** 目录层级视图模式；`tree` 带侧栏，`browser` 用面包屑单栏导航。 */
export const VIEW_MODES = ["tree", "browser"] as const;
export type ViewMode = (typeof VIEW_MODES)[number];

export const DEFAULT_VIEW_MODE: ViewMode = "tree";

export function isViewMode(value: unknown): value is ViewMode {
  return (
    typeof value === "string" && (VIEW_MODES as readonly string[]).includes(value)
  );
}

/** 读取持久化的默认视图模式；无值或值非法时回退到树形视图。 */
export function readViewMode(): ViewMode {
  return readSettings().defaultViewMode;
}
