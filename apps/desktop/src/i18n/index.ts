import i18n from "i18next";
import { useCallback } from "react";
import { initReactI18next, useTranslation } from "react-i18next";

import { readSettings } from "../lib/settings";
import en from "./locales/en.json";
import zhCN from "./locales/zh-CN.json";

export const SUPPORTED_LANGUAGES = ["zh-CN", "en"] as const;
export type SupportedLanguage = (typeof SUPPORTED_LANGUAGES)[number];

export const NAMESPACES = [
  "brand",
  "common",
  "archive",
  "progress",
  "settings",
  "view",
  "menu",
  "openFile",
  "password",
  "titlebar",
  "errors",
  "encoding",
  "doubleClickAsk",
] as const;

const FALLBACK_LANGUAGE: SupportedLanguage = "en";

/**
 * 初始语言来自统一设置；旧版 `zx.lang` 会在 [`readSettings`] 首次读取时
 * 迁移并删除。语言改动由 `useSettingsStore.setLanguage` 负责持久化。
 */
export function resolveInitialLanguage(): SupportedLanguage {
  if (typeof window === "undefined") {
    return FALLBACK_LANGUAGE;
  }

  return readSettings().language;
}

i18n.use(initReactI18next).init({
  resources: {
    "zh-CN": zhCN,
    en,
  },
  lng: resolveInitialLanguage(),
  fallbackLng: FALLBACK_LANGUAGE,
  supportedLngs: [...SUPPORTED_LANGUAGES],
  ns: [...NAMESPACES],
  defaultNS: "common",
  initAsync: false,
  returnEmptyString: false,
  returnObjects: false,
  interpolation: {
    escapeValue: false,
  },
});

export type Translate = (key: string, vars?: Record<string, unknown>) => string;

export function useT(): Translate {
  const { t } = useTranslation();

  return useCallback<Translate>(
    (key, vars) => {
      // 语言包按点号组织（`common.open`），i18next 用 `ns:key`；
      // 缺键时回退到调用方传入的完整键。
      const [head, ...rest] = key.split(".");
      const namespacedKey =
        rest.length > 0 && (NAMESPACES as readonly string[]).includes(head)
          ? `${head}:${rest.join(".")}`
          : key;

      return t(namespacedKey, {
        ...vars,
        defaultValue: key,
        returnObjects: false,
      });
    },
    [t],
  );
}

export default i18n;
