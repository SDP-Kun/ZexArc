import packageJson from "../../package.json";
import { useT } from "../i18n";
import { openUrl } from "../lib/commands";
import type { DoubleClickAction } from "../lib/doubleClick";
import { ENCODING_OPTIONS, type EncodingSetting } from "../lib/encoding";
import type { ConflictSetting, LanguageSetting, ThemeSetting } from "../lib/settings";
import type { ViewMode } from "../lib/viewMode";
import { useSettingsStore } from "../store/useSettingsStore";

/** 项目主页；仓库发布后在这里统一维护。 */
const PROJECT_URL = "https://github.com/sutonzex/zex-arc";
const LICENSE = "MIT OR Apache-2.0";

function BackIcon() {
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
      <path d="M9.75 3.25 5 8l4.75 4.75" />
    </svg>
  );
}

interface Choice<T extends string> {
  value: T;
  label: string;
}

function ChoiceGroup<T extends string>({
  legend,
  value,
  options,
  onChange,
  hint,
}: {
  legend: string;
  value: T;
  options: readonly Choice<T>[];
  onChange: (value: T) => void;
  hint?: string;
}) {
  return (
    <div className="zx-settings__choice">
      <span className="zx-settings__legend">{legend}</span>
      <div className="zx-choice-group" role="radiogroup" aria-label={legend}>
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            className="zx-choice"
            role="radio"
            aria-checked={value === option.value}
            onClick={() => onChange(option.value)}
          >
            {option.label}
          </button>
        ))}
      </div>
      {hint !== undefined && <span className="zx-settings__hint">{hint}</span>}
    </div>
  );
}

/**
 * 整页设置视图。
 *
 * 所有改动立即写入 `useSettingsStore` 并持久化；主题由 `ThemeProvider`
 * 应用到根元素，语言经 i18n 立即切换。返回按钮由上层决定回到哪个视图。
 */
export function SettingsView({ onBack }: { onBack: () => void }) {
  const t = useT();
  const settings = useSettingsStore();

  const themeOptions: readonly Choice<ThemeSetting>[] = [
    { value: "system", label: t("settings.themeSystem") },
    { value: "light", label: t("settings.themeLight") },
    { value: "dark", label: t("settings.themeDark") },
  ];
  const languageOptions: readonly Choice<LanguageSetting>[] = [
    { value: "zh-CN", label: t("settings.languageZh") },
    { value: "en", label: t("settings.languageEn") },
  ];
  const viewOptions: readonly Choice<ViewMode>[] = [
    { value: "tree", label: t("view.tree") },
    { value: "browser", label: t("view.browser") },
  ];
  const conflictOptions: readonly Choice<ConflictSetting>[] = [
    { value: "overwrite", label: t("settings.conflictOverwrite") },
    { value: "skip", label: t("settings.conflictSkip") },
  ];
  const encodingOptions: readonly Choice<EncodingSetting>[] =
    ENCODING_OPTIONS.map((option) => ({
      value: option.value,
      label: t(option.labelKey),
    }));
  const doubleClickOptions: readonly Choice<DoubleClickAction>[] = [
    { value: "open", label: t("settings.doubleClickOpen") },
    { value: "extract_here", label: t("settings.doubleClickExtractHere") },
    {
      value: "extract_to_folder",
      label: t("settings.doubleClickExtractToFolder"),
    },
    { value: "ask", label: t("settings.doubleClickAsk") },
    { value: "none", label: t("settings.doubleClickNone") },
  ];

  return (
    <section className="zx-settings" aria-labelledby="zx-settings-title">
      <header className="zx-settings__header">
        <button type="button" className="zx-button" onClick={onBack}>
          <BackIcon />
          {t("settings.back")}
        </button>
        <h1 className="zx-settings__title" id="zx-settings-title">
          {t("settings.title")}
        </h1>
      </header>

      <div className="zx-settings__body">
        <section className="zx-settings__section">
          <h2 className="zx-settings__section-title">{t("settings.appearance")}</h2>
          <ChoiceGroup
            legend={t("settings.theme")}
            value={settings.theme}
            options={themeOptions}
            onChange={settings.setTheme}
          />
          <ChoiceGroup
            legend={t("settings.language")}
            value={settings.language}
            options={languageOptions}
            onChange={settings.setLanguage}
          />
        </section>

        <section className="zx-settings__section">
          <h2 className="zx-settings__section-title">{t("settings.browsing")}</h2>
          <ChoiceGroup
            legend={t("settings.defaultView")}
            value={settings.defaultViewMode}
            options={viewOptions}
            onChange={settings.setViewMode}
          />
          <ChoiceGroup
            legend={t("settings.defaultEncoding")}
            value={settings.defaultEncoding}
            options={encodingOptions}
            onChange={settings.setDefaultEncoding}
            hint={t("settings.defaultEncodingHint")}
          />
        </section>

        <section className="zx-settings__section">
          <h2 className="zx-settings__section-title">
            {t("settings.extraction")}
          </h2>
          <ChoiceGroup
            legend={t("settings.conflict")}
            value={settings.conflict}
            options={conflictOptions}
            onChange={settings.setConflict}
          />
          <div className="zx-settings__row">
            <div className="zx-settings__row-text">
              <span className="zx-settings__label">
                {t("settings.openFolderAfterExtract")}
              </span>
              <span className="zx-settings__hint">
                {t("settings.openFolderAfterExtractHint")}
              </span>
            </div>
            <button
              type="button"
              className="zx-switch"
              role="switch"
              aria-checked={settings.openFolderAfterExtract}
              aria-label={t("settings.openFolderAfterExtract")}
              onClick={() =>
                settings.setOpenFolderAfterExtract(
                  !settings.openFolderAfterExtract,
                )
              }
            >
              <span className="zx-switch__thumb" />
            </button>
          </div>
        </section>

        <section className="zx-settings__section">
          <h2 className="zx-settings__section-title">{t("settings.doubleClick")}</h2>
          <p className="zx-settings__hint">{t("settings.doubleClickHint")}</p>
          <ChoiceGroup
            legend={t("settings.doubleClickAction")}
            value={settings.doubleClick.defaultAction}
            options={doubleClickOptions}
            onChange={settings.setDoubleClickAction}
          />
          <div className="zx-settings__choice">
            <label
              className="zx-settings__legend"
              htmlFor="zx-settings-double-click-destination"
            >
              {t("settings.doubleClickDestination")}
            </label>
            <input
              id="zx-settings-double-click-destination"
              className="zx-settings__input"
              type="text"
              spellCheck={false}
              value={settings.doubleClick.params.destination}
              onChange={(event) =>
                settings.setDoubleClickParams({
                  destination: event.target.value,
                })
              }
            />
            <span className="zx-settings__hint">
              {t("settings.doubleClickDestinationHint")}
            </span>
          </div>
          <ChoiceGroup
            legend={t("settings.doubleClickConflict")}
            value={settings.doubleClick.params.conflict}
            options={conflictOptions}
            onChange={(conflict) => settings.setDoubleClickParams({ conflict })}
          />
          <ChoiceGroup
            legend={t("settings.doubleClickEncoding")}
            value={settings.doubleClick.params.encoding}
            options={encodingOptions}
            onChange={(encoding) =>
              settings.setDoubleClickParams({ encoding })
            }
          />
          <div className="zx-settings__row">
            <div className="zx-settings__row-text">
              <span className="zx-settings__label">
                {t("settings.doubleClickOpenFolder")}
              </span>
            </div>
            <button
              type="button"
              className="zx-switch"
              role="switch"
              aria-checked={settings.doubleClick.params.openFolderAfter}
              aria-label={t("settings.doubleClickOpenFolder")}
              onClick={() =>
                settings.setDoubleClickParams({
                  openFolderAfter: !settings.doubleClick.params.openFolderAfter,
                })
              }
            >
              <span className="zx-switch__thumb" />
            </button>
          </div>
        </section>

        <section className="zx-settings__section">
          <h2 className="zx-settings__section-title">{t("settings.about")}</h2>
          <dl className="zx-about">
            <div className="zx-about__row">
              <dt>{t("settings.version")}</dt>
              <dd>{packageJson.version}</dd>
            </div>
            <div className="zx-about__row">
              <dt>{t("settings.license")}</dt>
              <dd>{LICENSE}</dd>
            </div>
            <div className="zx-about__row">
              <dt>{t("settings.project")}</dt>
              <dd>
                <a
                  className="zx-link"
                  href={PROJECT_URL}
                  target="_blank"
                  rel="noreferrer"
                  onClick={(event) => {
                    // WebView 默认不允许新窗口；优先交给系统浏览器，
                    // 在普通浏览器调试时退回 window.open。
                    event.preventDefault();
                    void openUrl(PROJECT_URL).catch(() => {
                      window.open(PROJECT_URL, "_blank", "noopener,noreferrer");
                    });
                  }}
                >
                  {t("settings.projectLink")}
                </a>
              </dd>
            </div>
          </dl>
        </section>
      </div>
    </section>
  );
}
