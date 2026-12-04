import type { ReactNode } from "react";

import i18n, { useT } from "../i18n";
import type { ViewMode } from "../lib/viewMode";
import { useSettingsStore } from "../store/useSettingsStore";
import { useTheme, type ThemeMode } from "../theme/ThemeProvider";

interface PreferenceControlsProps {
  /** 当前目录视图模式。 */
  viewMode?: ViewMode;
  onViewModeChange?: (mode: ViewMode) => void;
  /** 打开整页设置视图。 */
  onOpenSettings?: () => void;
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
      viewBox="0 0 24 24"
      width="15"
      height="15"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
      <circle cx="12" cy="12" r="3" />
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

/**
 * 视图模式 / 主题 / 语言 / 设置入口。
 *
 * 原工具栏右侧的一组按钮，移入状态栏后使用同一套语义（radiogroup 的
 * `aria-pressed`、按钮的可访问名称），只是尺寸由状态栏的 CSS 缩小。
 */
export function PreferenceControls({
  viewMode = "tree",
  onViewModeChange,
  onOpenSettings,
}: PreferenceControlsProps) {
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
    <div className="zx-statusbar__controls">
      <div className="zx-segment" role="group" aria-label={t("view.label")}>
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
  );
}
