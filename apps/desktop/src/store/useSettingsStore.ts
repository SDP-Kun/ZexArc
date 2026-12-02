import { create } from "zustand";

import i18n from "../i18n";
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
  });
}

export const useSettingsStore = create<SettingsState>((set, get) => ({
  ...readSettings(),

  setTheme: (theme) => {
    set({ theme });
    persist(get());
  },
  setLanguage: (language) => {
    set({ language });
    persist(get());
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
}));
