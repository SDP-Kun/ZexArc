import { create } from "zustand";

import i18n from "../i18n";
import type {
  DoubleClickAction,
  DoubleClickParams,
} from "../lib/doubleClick";
import type { EncodingSetting } from "../lib/encoding";
import {
  readSettings,
  writeSettings,
  type ConflictSetting,
  type LanguageSetting,
  type Settings,
  type ThemeSetting,
} from "../lib/settings";
import type { ViewMode } from "../lib/viewMode";

/**
 * 运行时设置状态。
 *
 * 字段与 [`Settings`] 一一对应；所有 setter 同时更新内存与
 * `localStorage['zx.settings']`。主题进入 DOM 由 `ThemeProvider` 负责，
 * 语言通过 i18n 立即生效。
 */
export interface SettingsState extends Settings {
  setTheme: (theme: ThemeSetting) => void;
  setLanguage: (language: LanguageSetting) => void;
  setViewMode: (mode: ViewMode) => void;
  setConflict: (conflict: ConflictSetting) => void;
  setOpenFolderAfterExtract: (open: boolean) => void;
  setDefaultEncoding: (encoding: EncodingSetting) => void;
  /** 改默认双击动作，保留参数与按扩展名的覆盖。 */
  setDoubleClickAction: (action: DoubleClickAction) => void;
  /** 合并动作参数；未提供的字段保持原值。 */
  setDoubleClickParams: (params: Partial<DoubleClickParams>) => void;
  /** 写入或覆盖某个扩展名的动作；键统一小写。 */
  setDoubleClickOverride: (extension: string, action: DoubleClickAction) => void;
  /** 删除某个扩展名的覆盖。 */
  clearDoubleClickOverride: (extension: string) => void;
}

/** 只把持久化字段写回存储，不序列化 setter。 */
function persist(state: SettingsState): void {
  writeSettings({
    schemaVersion: state.schemaVersion,
    theme: state.theme,
    language: state.language,
    defaultViewMode: state.defaultViewMode,
    conflict: state.conflict,
    openFolderAfterExtract: state.openFolderAfterExtract,
    defaultEncoding: state.defaultEncoding,
    doubleClick: state.doubleClick,
  });
}

/** 语言也反映到文档语言，屏幕阅读器与浏览器翻译依赖它。 */
function applyDocumentLanguage(language: LanguageSetting): void {
  if (typeof document !== "undefined") {
    document.documentElement.lang = language;
  }
}

const initialSettings = readSettings();
applyDocumentLanguage(initialSettings.language);

export const useSettingsStore = create<SettingsState>((set, get) => ({
  ...initialSettings,

  setTheme: (theme) => {
    set({ theme });
    persist(get());
  },
  setLanguage: (language) => {
    set({ language });
    persist(get());
    applyDocumentLanguage(language);
    void i18n.changeLanguage(language);
  },
  setViewMode: (defaultViewMode) => {
    set({ defaultViewMode });
    persist(get());
  },
  setConflict: (conflict) => {
    set({ conflict });
    persist(get());
  },
  setOpenFolderAfterExtract: (openFolderAfterExtract) => {
    set({ openFolderAfterExtract });
    persist(get());
  },
  setDefaultEncoding: (defaultEncoding) => {
    set({ defaultEncoding });
    persist(get());
  },
  setDoubleClickAction: (action) => {
    set((state) => ({
      doubleClick: { ...state.doubleClick, defaultAction: action },
    }));
    persist(get());
  },
  setDoubleClickParams: (params) => {
    set((state) => ({
      doubleClick: {
        ...state.doubleClick,
        params: { ...state.doubleClick.params, ...params },
      },
    }));
    persist(get());
  },
  setDoubleClickOverride: (extension, action) => {
    const key = extension.toLowerCase();
    set((state) => ({
      doubleClick: {
        ...state.doubleClick,
        overrides: { ...state.doubleClick.overrides, [key]: { action } },
      },
    }));
    persist(get());
  },
  clearDoubleClickOverride: (extension) => {
    const key = extension.toLowerCase();
    set((state) => {
      const overrides = { ...state.doubleClick.overrides };
      delete overrides[key];
      return { doubleClick: { ...state.doubleClick, overrides } };
    });
    persist(get());
  },
}));
