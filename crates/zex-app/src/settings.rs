//! 持久化设置。
//!
//! 字段名与旧前端保持一致（`camelCase`），`schemaVersion` 仍为 1。读取时
//! 逐字段回退：单个字段类型错误只重置该字段，不丢其它有效设置。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 当前设置 schema 版本。
pub const SETTINGS_SCHEMA_VERSION: u32 = 1;

/// 主题设置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSetting {
    #[default]
    System,
    Light,
    Dark,
}

/// 界面语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LanguageSetting {
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[default]
    #[serde(rename = "en")]
    En,
}

/// 默认目录视图。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    #[default]
    Tree,
    Browser,
}

/// 解压冲突策略（UI 目前只暴露覆盖与跳过）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ConflictSetting {
    #[default]
    Overwrite,
    Skip,
}

/// 文件名编码设置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EncodingSetting {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "utf-8")]
    Utf8,
    #[serde(rename = "gbk")]
    Gbk,
    #[serde(rename = "big5")]
    Big5,
    #[serde(rename = "shift-jis")]
    ShiftJis,
    #[serde(rename = "cp437")]
    Cp437,
}

/// 双击压缩包时的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DoubleClickAction {
    #[default]
    Open,
    ExtractHere,
    ExtractToFolder,
    Ask,
    None,
}

/// 单个扩展名的覆盖动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoubleClickOverride {
    pub action: DoubleClickAction,
}

/// 双击动作的默认参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoubleClickParams {
    /// 目标模板；`{archive_dir}` 等占位符由 Task 4 展开。
    pub destination: String,
    pub conflict: ConflictSetting,
    pub encoding: EncodingSetting,
    pub open_folder_after: bool,
}

impl Default for DoubleClickParams {
    fn default() -> Self {
        Self {
            destination: "{archive_dir}".to_owned(),
            conflict: ConflictSetting::Overwrite,
            encoding: EncodingSetting::Auto,
            open_folder_after: true,
        }
    }
}

/// 双击设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoubleClickSettings {
    pub default_action: DoubleClickAction,
    pub params: DoubleClickParams,
    /// 扩展名（小写，如 `tar.gz`）到动作的覆盖。
    pub overrides: BTreeMap<String, DoubleClickOverride>,
}

impl Default for DoubleClickSettings {
    fn default() -> Self {
        Self {
            default_action: DoubleClickAction::Open,
            params: DoubleClickParams::default(),
            overrides: BTreeMap::new(),
        }
    }
}

/// 持久化设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub theme: ThemeSetting,
    pub language: LanguageSetting,
    pub default_view_mode: ViewMode,
    pub conflict: ConflictSetting,
    pub open_folder_after_extract: bool,
    pub default_encoding: EncodingSetting,
    pub double_click: DoubleClickSettings,
    /// 是否注册资源管理器右键菜单。
    pub shell_context_menu: bool,
    /// 是否注册文件关联（OpenWithProgids）。
    pub file_associations: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            theme: ThemeSetting::System,
            language: system_language(),
            default_view_mode: ViewMode::Tree,
            conflict: ConflictSetting::Overwrite,
            open_folder_after_extract: true,
            default_encoding: EncodingSetting::Auto,
            double_click: DoubleClickSettings::default(),
            shell_context_menu: false,
            file_associations: false,
        }
    }
}

/// 首次启动按系统语言选择中英文。
fn system_language() -> LanguageSetting {
    match sys_locale::get_locale() {
        Some(locale) if locale.to_ascii_lowercase().starts_with("zh") => LanguageSetting::ZhCn,
        _ => LanguageSetting::En,
    }
}

/// 设置文件路径：`%APPDATA%\com.sutonzex.zexarch\settings.json`。
pub fn settings_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.sutonzex.zexarch")
        .join("settings.json")
}

/// 读取设置；文件缺失、JSON 损坏或 schema 不匹配都返回默认值。
pub fn load_settings(path: &Path) -> Settings {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Settings::default();
    };
    let text = text.trim_start_matches('\u{feff}');
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Settings::default();
    };
    let mut settings = normalize(&value).unwrap_or_default();
    // 旧配置里的「什么都不做」已移除，按「先询问」处理。
    if settings.double_click.default_action == DoubleClickAction::None {
        settings.double_click.default_action = DoubleClickAction::Ask;
    }
    settings
}

/// 写入设置；先写同目录临时文件，再替换目标。
pub fn save_settings(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path)
}

/// 把未知 JSON 归一化成完整设置；schema 不匹配返回 `None`。
fn normalize(value: &serde_json::Value) -> Option<Settings> {
    let object = value.as_object()?;
    if object.get("schemaVersion")?.as_u64()? != SETTINGS_SCHEMA_VERSION as u64 {
        return None;
    }

    let defaults = Settings::default();
    Some(Settings {
        schema_version: SETTINGS_SCHEMA_VERSION,
        theme: field(object, "theme").unwrap_or(defaults.theme),
        language: field(object, "language").unwrap_or(defaults.language),
        default_view_mode: field(object, "defaultViewMode").unwrap_or(defaults.default_view_mode),
        conflict: field(object, "conflict").unwrap_or(defaults.conflict),
        open_folder_after_extract: field(object, "openFolderAfterExtract")
            .unwrap_or(defaults.open_folder_after_extract),
        default_encoding: field(object, "defaultEncoding").unwrap_or(defaults.default_encoding),
        double_click: normalize_double_click(object.get("doubleClick"), &defaults.double_click),
        shell_context_menu: field(object, "shellContextMenu")
            .unwrap_or(defaults.shell_context_menu),
        file_associations: field(object, "fileAssociations").unwrap_or(defaults.file_associations),
    })
}

/// 逐字段归一化双击设置。
fn normalize_double_click(
    value: Option<&serde_json::Value>,
    defaults: &DoubleClickSettings,
) -> DoubleClickSettings {
    let Some(object) = value.and_then(serde_json::Value::as_object) else {
        return defaults.clone();
    };

    let params = object.get("params").and_then(serde_json::Value::as_object);
    let mut overrides = BTreeMap::new();
    if let Some(raw) = object
        .get("overrides")
        .and_then(serde_json::Value::as_object)
    {
        for (key, value) in raw {
            if key.is_empty() {
                continue;
            }
            if let Ok(parsed) = serde_json::from_value::<DoubleClickOverride>(value.clone()) {
                overrides.insert(key.to_ascii_lowercase(), parsed);
            }
        }
    }

    DoubleClickSettings {
        default_action: field(object, "defaultAction").unwrap_or(defaults.default_action),
        params: DoubleClickParams {
            destination: params
                .and_then(|p| field(p, "destination"))
                .filter(|value: &String| !value.trim().is_empty())
                .unwrap_or_else(|| defaults.params.destination.clone()),
            conflict: params
                .and_then(|p| field(p, "conflict"))
                .unwrap_or(defaults.params.conflict),
            encoding: params
                .and_then(|p| field(p, "encoding"))
                .unwrap_or(defaults.params.encoding),
            open_folder_after: params
                .and_then(|p| field(p, "openFolderAfter"))
                .unwrap_or(defaults.params.open_folder_after),
        },
        overrides,
    }
}

fn field<T: serde::de::DeserializeOwned>(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<T> {
    object
        .get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_settings_as_camel_case_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = Settings {
            language: LanguageSetting::ZhCn,
            double_click: DoubleClickSettings {
                default_action: DoubleClickAction::ExtractHere,
                ..DoubleClickSettings::default()
            },
            ..Settings::default()
        };

        save_settings(&path, &settings).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"schemaVersion\""));
        assert!(text.contains("\"defaultViewMode\""));
        assert_eq!(load_settings(&path), settings);
    }

    #[test]
    fn missing_or_broken_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();

        assert_eq!(
            load_settings(&dir.path().join("nope.json")),
            Settings::default()
        );

        let broken = dir.path().join("broken.json");
        std::fs::write(&broken, "{not json").unwrap();
        assert_eq!(load_settings(&broken), Settings::default());
    }

    #[test]
    fn wrong_schema_version_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"schemaVersion":2,"language":"zh-CN"}"#).unwrap();

        assert_eq!(load_settings(&path), Settings::default());
    }

    #[test]
    fn bad_field_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"schemaVersion":1,"theme":"neon","language":"zh-CN"}"#,
        )
        .unwrap();

        let settings = load_settings(&path);

        assert_eq!(settings.theme, ThemeSetting::System);
        assert_eq!(settings.language, LanguageSetting::ZhCn);
    }

    #[test]
    fn accepts_override_objects() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"schemaVersion":1,"doubleClick":{"overrides":{"tar.gz":{"action":"extract_here"}}}}"#,
        )
        .unwrap();

        let settings = load_settings(&path);

        assert_eq!(
            settings.double_click.overrides.get("tar.gz"),
            Some(&DoubleClickOverride {
                action: DoubleClickAction::ExtractHere
            })
        );
    }
}
