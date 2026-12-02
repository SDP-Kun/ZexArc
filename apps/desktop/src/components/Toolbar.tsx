import type { ReactNode } from "react";

import i18n, { useT } from "../i18n";
import { useTheme, type ThemeMode } from "../theme/ThemeProvider";

interface ToolbarProps {
  /** 打开动作是否可用；读取或解压期间禁用。 */
  canOpen?: boolean;
  /** 已打开归档且没有任务在跑时才允许解压。 */
  canExtract?: boolean;
  onOpen?: () => void;
  onExtract?: () => void;
}

function ArchiveMark() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="15"
      height="15"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.35"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M2.25 5.25h11.5v8.5H2.25v-8.5Z" />
      <path d="M1.5 2.25h13v3h-13v-3Z" />
      <path d="M7 8h2v2.4H7V8Z" />
    </svg>
  );
}

function OpenIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M1.75 4.5c0-.55.45-1 1-1h3.1l1.4 1.5h5.4c.55 0 1 .45 1 1v1H1.75v-2.5Z" />
      <path d="M2.4 7h11.9l-1.5 6.25H3.9L2.4 7Z" />
    </svg>
  );
}

function ExtractIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M8 2v7.2" />
      <path d="M5.2 6.6 8 9.4l2.8-2.8" />
      <path d="M2.25 10.75v2.5h11.5v-2.5" />
    </svg>
  );
}

function MonitorIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <rect x="1.75" y="2.5" width="12.5" height="8.5" rx="1" />
      <path d="M5.5 13.5h5M8 11v2.5" strokeLinecap="round" />
    </svg>
  );
}

function SunIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <circle cx="8" cy="8" r="2.6" />
      <path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M12.6 3.4l-1.1 1.1M4.5 11.5l-1.1 1.1" />
    </svg>
  );
}

function MoonIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M13.2 9.6A5.7 5.7 0 0 1 6.4 2.8 5.7 5.7 0 1 0 13.2 9.6Z" />
    </svg>
  );
}

export function Toolbar({
  canOpen = true,
  canExtract = false,
  onOpen,
  onExtract,
}: ToolbarProps) {
  const t = useT();
  const { mode, setMode } = useTheme();
  const isChinese = i18n.language.startsWith("zh");

  const themeOptions: {
    mode: ThemeMode;
    label: string;
    icon: ReactNode;
  }[] = [
    { mode: "system", label: t("settings.themeSystem"), icon: <MonitorIcon /> },
    { mode: "light", label: t("settings.themeLight"), icon: <SunIcon /> },
    { mode: "dark", label: t("settings.themeDark"), icon: <MoonIcon /> },
  ];

  return (
    <header className="zx-toolbar">
      <div className="zx-brand">
        <span className="zx-brand__mark" aria-hidden="true">
          <ArchiveMark />
        </span>
        <span className="zx-brand__name">ZexArch</span>
      </div>

      <div className="zx-toolbar__actions">
        <button
          type="button"
          className="zx-button"
          onClick={onOpen}
          disabled={!canOpen}
        >
          <OpenIcon />
          {t("common.open")}
        </button>
        <button
          type="button"
          className="zx-button zx-button--primary"
          onClick={onExtract}
          disabled={!canExtract}
        >
          <ExtractIcon />
          {t("common.extract")}
        </button>
      </div>

      <div className="zx-toolbar__spacer" />

      <div className="zx-toolbar__controls">
        <div
          className="zx-segment"
          role="group"
          aria-label={t("settings.theme")}
        >
          {themeOptions.map((option) => (
            <button
              key={option.mode}
              type="button"
              className="zx-segment__btn"
              aria-label={option.label}
              aria-pressed={mode === option.mode}
              title={option.label}
              onClick={() => setMode(option.mode)}
            >
              {option.icon}
            </button>
          ))}
        </div>

        <div
          className="zx-segment zx-segment--text"
          role="group"
          aria-label={t("settings.language")}
        >
          <button
            type="button"
            className="zx-segment__btn"
            lang="zh-CN"
            aria-pressed={isChinese}
            onClick={() => void i18n.changeLanguage("zh-CN")}
          >
            {t("settings.languageZh")}
          </button>
          <button
            type="button"
            className="zx-segment__btn"
            lang="en"
            aria-pressed={!isChinese}
            onClick={() => void i18n.changeLanguage("en")}
          >
            {t("settings.languageEn")}
          </button>
        </div>
      </div>
    </header>
  );
}
