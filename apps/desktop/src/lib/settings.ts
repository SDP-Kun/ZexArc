import {
  createDefaultDoubleClick,
  type DoubleClickAction,
  type DoubleClickOverride,
  type DoubleClickSettings,
} from "./doubleClick";
import type { EncodingSetting } from "./encoding";
import { ENCODING_SETTINGS } from "./encoding";
import type { ViewMode } from "./viewMode";

/** 主题设置：跟随系统、浅色、深色。 */
export type ThemeSetting = "system" | "light" | "dark";
/** 界面语言。 */
export type LanguageSetting = "zh-CN" | "en";
/** 解压冲突策略。 */
export type ConflictSetting = "overwrite" | "skip";

/**
 * 持久化设置；`schemaVersion` 为后续迁移保留。
 *
 * 读取时永远返回完整对象：缺失、类型错误或存储损坏的字段回退到默认值，
 * 旧版本的 `zx.theme` / `zx.lang` / `zx.viewMode` 在首次读取时迁移。
 * 新增字段不抬 `schemaVersion`：旧 schema 文件缺键按默认值读
 * （`defaultEncoding` 缺失即 `"auto"`），与字段级回退同一套机制。
 */
export interface Settings {
  schemaVersion: 1;
  theme: ThemeSetting;
  language: LanguageSetting;
  defaultViewMode: ViewMode;
  conflict: ConflictSetting;
  openFolderAfterExtract: boolean;
  /** 新开归档时的文件名编码默认值；`"auto"` 表示自动探测。 */
  defaultEncoding: EncodingSetting;
  /** 双击压缩包时的动作与参数。 */
  doubleClick: DoubleClickSettings;
}

export const SETTINGS_STORAGE_KEY = "zx.settings";
export const SETTINGS_SCHEMA_VERSION = 1;

/** 旧版独立键；迁移后删除，避免两套状态并存。 */
export const LEGACY_THEME_KEY = "zx.theme";
export const LEGACY_LANGUAGE_KEY = "zx.lang";
export const LEGACY_VIEW_MODE_KEY = "zx.viewMode";

const THEMES: readonly ThemeSetting[] = ["system", "light", "dark"];
const LANGUAGES: readonly LanguageSetting[] = ["zh-CN", "en"];
const VIEW_MODES: readonly ViewMode[] = ["tree", "browser"];
const CONFLICTS: readonly ConflictSetting[] = ["overwrite", "skip"];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isOneOf<T extends string>(
  value: unknown,
  allowed: readonly T[],
): value is T {
  return typeof value === "string" && (allowed as readonly string[]).includes(value);
}

/** 双击动作白名单。 */
const DOUBLE_CLICK_ACTIONS: readonly DoubleClickAction[] = [
  "open",
  "extract_here",
  "extract_to_folder",
  "ask",
  "none",
];

/** 归一化单条扩展名覆盖；非法形状返回 `null`，由调用方丢弃。 */
function normalizeOverride(value: unknown): DoubleClickOverride | null {
  if (!isRecord(value) || !isOneOf(value.action, DOUBLE_CLICK_ACTIONS)) {
    return null;
  }
  return { action: value.action };
}

/**
 * 归一化双击设置；缺失或整体非法时回退默认值。
 *
 * 逐字段校验而不是整块替换：用户改坏了一个扩展名覆盖，不该把其它有效
 * 设置一起清掉。模板为空白串时落回默认模板——空模板会在解析阶段退化成
 * 归档目录，读入时直接修好，界面才不会显示一个空输入框。
 */
function normalizeDoubleClick(value: unknown): DoubleClickSettings {
  const defaults = createDefaultDoubleClick();
  if (!isRecord(value)) {
    return defaults;
  }

  const params = isRecord(value.params) ? value.params : {};
  const overrides: Record<string, DoubleClickOverride> = {};
  if (isRecord(value.overrides)) {
    for (const [key, override] of Object.entries(value.overrides)) {
      const normalized = normalizeOverride(override);
      if (normalized !== null && key !== "") {
        overrides[key.toLowerCase()] = normalized;
      }
    }
  }

  return {
    defaultAction: isOneOf(value.defaultAction, DOUBLE_CLICK_ACTIONS)
      ? value.defaultAction
      : defaults.defaultAction,
    params: {
      destination:
        typeof params.destination === "string" &&
        params.destination.trim() !== ""
          ? params.destination
          : defaults.params.destination,
      conflict: isOneOf(params.conflict, CONFLICTS)
        ? params.conflict
        : defaults.params.conflict,
      encoding: isOneOf(params.encoding, ENCODING_SETTINGS)
        ? params.encoding
        : defaults.params.encoding,
      openFolderAfter:
        typeof params.openFolderAfter === "boolean"
          ? params.openFolderAfter
          : defaults.params.openFolderAfter,
    },
    overrides,
  };
}

/** 首次启动时按系统语言选择中英文，与旧版行为一致。 */
function systemLanguage(): LanguageSetting {
  if (typeof navigator === "undefined") {
    return "en";
  }
  return navigator.language.toLowerCase().startsWith("zh") ? "zh-CN" : "en";
}

/** 尚未写入任何设置时使用的默认值。 */
export function createDefaultSettings(): Settings {
  return {
    schemaVersion: SETTINGS_SCHEMA_VERSION,
    theme: "system",
    language: systemLanguage(),
    defaultViewMode: "tree",
    conflict: "overwrite",
    openFolderAfterExtract: true,
    defaultEncoding: "auto",
    doubleClick: createDefaultDoubleClick(),
  };
}

/**
 * 把未知 JSON 归一化成完整设置；`null` 表示对象结构不可用。
 *
 * 字段级错误单独回退，允许未来版本新增字段而不影响旧客户端。
 */
function normalize(value: unknown): Settings | null {
  if (!isRecord(value) || value.schemaVersion !== SETTINGS_SCHEMA_VERSION) {
    return null;
  }

  const defaults = createDefaultSettings();
  return {
    schemaVersion: SETTINGS_SCHEMA_VERSION,
    theme: isOneOf(value.theme, THEMES) ? value.theme : defaults.theme,
    language: isOneOf(value.language, LANGUAGES)
      ? value.language
      : defaults.language,
    defaultViewMode: isOneOf(value.defaultViewMode, VIEW_MODES)
      ? value.defaultViewMode
      : defaults.defaultViewMode,
    conflict: isOneOf(value.conflict, CONFLICTS)
      ? value.conflict
      : defaults.conflict,
    openFolderAfterExtract:
      typeof value.openFolderAfterExtract === "boolean"
        ? value.openFolderAfterExtract
        : defaults.openFolderAfterExtract,
    defaultEncoding: isOneOf(value.defaultEncoding, ENCODING_SETTINGS)
      ? value.defaultEncoding
      : defaults.defaultEncoding,
    doubleClick: normalizeDoubleClick(value.doubleClick),
  };
}

function readItem(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** 读取全部旧键；没有任何旧键时返回 null。 */
function migrateLegacy(): Settings | null {
  let found = false;
  const settings = createDefaultSettings();

  const theme = readItem(LEGACY_THEME_KEY);
  if (theme !== null) {
    found = true;
    if (isOneOf(theme, THEMES)) {
      settings.theme = theme;
    }
  }

  const language = readItem(LEGACY_LANGUAGE_KEY);
  if (language !== null) {
    found = true;
    if (isOneOf(language, LANGUAGES)) {
      settings.language = language;
    }
  }

  const viewMode = readItem(LEGACY_VIEW_MODE_KEY);
  if (viewMode !== null) {
    found = true;
    if (isOneOf(viewMode, VIEW_MODES)) {
      settings.defaultViewMode = viewMode;
    }
  }

  return found ? settings : null;
}

function removeLegacyKeys(): void {
  try {
    window.localStorage.removeItem(LEGACY_THEME_KEY);
    window.localStorage.removeItem(LEGACY_LANGUAGE_KEY);
    window.localStorage.removeItem(LEGACY_VIEW_MODE_KEY);
  } catch {
    // 删除失败不影响本次会话；下次读取会再尝试。
  }
}

/** 读取设置；任何失败都回退到默认值，绝不抛错。 */
export function readSettings(): Settings {
  if (typeof window === "undefined") {
    return createDefaultSettings();
  }

  let raw: string | null = null;
  try {
    raw = window.localStorage.getItem(SETTINGS_STORAGE_KEY);
  } catch {
    return createDefaultSettings();
  }

  if (raw !== null) {
    try {
      const parsed = normalize(JSON.parse(raw));
      if (parsed !== null) {
        removeLegacyKeys();
        return parsed;
      }
    } catch {
      // 损坏的 JSON 按“未写入”处理，继续尝试旧键迁移。
    }
  }

  const migrated = migrateLegacy();
  if (migrated !== null) {
    writeSettings(migrated);
    removeLegacyKeys();
    return migrated;
  }

  return createDefaultSettings();
}

/** 写入设置；隐私模式或配额不足时静默忽略。 */
export function writeSettings(settings: Settings): void {
  if (typeof window === "undefined") {
    return;
  }

  try {
    window.localStorage.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify(settings),
    );
  } catch {
    // 写不进去也不影响本次会话。
  }
}
