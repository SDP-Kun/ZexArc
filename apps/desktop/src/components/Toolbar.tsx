import type { ReactNode } from "react";

import i18n, { useT } from "../i18n";
import type { ViewMode } from "../lib/viewMode";
import { useSettingsStore } from "../store/useSettingsStore";
import { useTheme, type ThemeMode } from "../theme/ThemeProvider";

interface ToolbarProps {
  /** 打开动作是否可用；读取或解压期间禁用。 */
  canOpen?: boolean;
  /** 已打开归档且没有任务在跑时才允许解压。 */
  canExtract?: boolean;
  /** 当前目录视图模式。 */
  viewMode?: ViewMode;
  onOpen?: () => void;
  onExtract?: () => void;
  onViewModeChange?: (mode: ViewMode) => void;
  /** 打开整页设置视图。 */
  onOpenSettings?: () => void;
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

function TreeIcon() {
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
      <path d="M3 2.5v4.25h4.25V11" />
      <path d="M10.75 6.75H8.5" />
      <rect x="1.75" y="1.5" width="2.5" height="2.5" rx="0.5" />
      <rect x="9.25" y="5.5" width="2.5" height="2.5" rx="0.5" />
      <rect x="1.75" y="10.25" width="2.5" height="2.5" rx="0.5" />
    </svg>
  );
}

function GearIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="15"
      height="15"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 1.75v1.4M8 12.85v1.4M1.75 8h1.4M12.85 8h1.4M3.58 3.58l.99.99M11.43 11.43l.99.99M12.42 3.58l-.99.99M4.57 11.43l-.99.99" />
    </svg>
  );
}

function ListIcon() {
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
      <path d="M5.5 3.5h9M5.5 8h9M5.5 12.5h9" />
      <circle cx="2.4" cy="3.5" r="0.9" fill="currentColor" stroke="none" />
      <circle cx="2.4" cy="8" r="0.9" fill="currentColor" stroke="none" />
      <circle cx="2.4" cy="12.5" r="0.9" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function Toolbar({
  canOpen = true,
  canExtract = false,
  viewMode = "tree",
  onOpen,
  onExtract,
  onViewModeChange,
  onOpenSettings,
}: ToolbarProps) {
  const t = useT();
  const { mode, setMode } = useTheme();
  const setLanguage = useSettingsStore((state) => state.setLanguage);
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
          aria-label={t("view.label")}
        >
          {(
            [
              { mode: "tree", label: t("view.tree"), icon: <TreeIcon /> },
              {
                mode: "browser",
                label: t("view.browser"),
                icon: <ListIcon />,
              },
            ] as const
          ).map((option) => (
            <button
              key={option.mode}
              type="button"
              className="zx-segment__btn"
              aria-label={option.label}
              aria-pressed={viewMode === option.mode}
              title={option.label}
              onClick={() => onViewModeChange?.(option.mode)}
            >
              {option.icon}
            </button>
          ))}
        </div>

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
            onClick={() => setLanguage("zh-CN")}
          >
            {t("settings.languageZh")}
          </button>
          <button
            type="button"
            className="zx-segment__btn"
            lang="en"
            aria-pressed={!isChinese}
            onClick={() => setLanguage("en")}
          >
            {t("settings.languageEn")}
          </button>
        </div>

        <button
          type="button"
          className="zx-icon-button"
          aria-label={t("settings.open")}
          title={t("settings.open")}
          onClick={onOpenSettings}
        >
          <GearIcon />
        </button>
      </div>
    </header>
  );
}
