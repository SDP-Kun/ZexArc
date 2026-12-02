import i18n from "i18next";
import { useCallback } from "react";
import { initReactI18next, useTranslation } from "react-i18next";

import en from "./locales/en.json";
import zhCN from "./locales/zh-CN.json";

export const SUPPORTED_LANGUAGES = ["zh-CN", "en"] as const;
export type SupportedLanguage = (typeof SUPPORTED_LANGUAGES)[number];

export const NAMESPACES = [
  "common",
  "archive",
  "progress",
  "settings",
  "view",
  "menu",
  "openFile",
  "titlebar",
  "errors",
] as const;

const FALLBACK_LANGUAGE: SupportedLanguage = "en";
const LANGUAGE_STORAGE_KEY = "zx.lang";

function isSupportedLanguage(value: unknown): value is SupportedLanguage {
  return (
    typeof value === "string" &&
    (SUPPORTED_LANGUAGES as readonly string[]).includes(value)
  );
}

function readStoredLanguage(): SupportedLanguage | null {
  try {
    const stored = window.localStorage.getItem(LANGUAGE_STORAGE_KEY);
    return isSupportedLanguage(stored) ? stored : null;
  } catch {
    // localStorage 可能被隐私模式禁用；此时退回系统语言。
    return null;
  }
}

export function resolveInitialLanguage(): SupportedLanguage {
  if (typeof window === "undefined") {
    return FALLBACK_LANGUAGE;
  }

  const stored = readStoredLanguage();
  if (stored !== null) {
    return stored;
  }

  return navigator.language.startsWith("zh") ? "zh-CN" : FALLBACK_LANGUAGE;
}

function persistLanguage(language: string): void {
  if (typeof window === "undefined") {
    return;
  }

  try {
    window.localStorage.setItem(LANGUAGE_STORAGE_KEY, language);
  } catch {
    // 写不进去也不影响本次会话的语言。
  }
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

i18n.on("languageChanged", persistLanguage);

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
