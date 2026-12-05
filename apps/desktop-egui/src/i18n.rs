//! 界面文案。
//!
//! 只保留一个枚举与两张静态表，避免为两个语言引入完整的 i18n 框架。

use zex_app::LanguageSetting;

/// 界面文案键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Open,
    Extract,
    Settings,
    Back,
    Appearance,
    Browsing,
    Extraction,
    Theme,
    ThemeSystem,
    ThemeLight,
    ThemeDark,
    Language,
    LanguageZh,
    LanguageEn,
    DefaultView,
    ViewTree,
    ViewBrowser,
    Conflict,
    ConflictOverwrite,
    ConflictSkip,
    EncodingAuto,
    EncodingUtf8,
    EncodingGbk,
    EncodingBig5,
    EncodingShiftJis,
    EncodingCp437,
    DefaultEncoding,
    DefaultEncodingHint,
    OpenFolderAfterExtract,
    OpenFolderAfterExtractHint,
    DoubleClick,
    DoubleClickHint,
    DefaultAction,
    Destination,
    DestinationHint,
    DoubleClickOpen,
    DoubleClickExtractHere,
    DoubleClickExtractToFolder,
    DoubleClickAsk,
    DoubleClickNone,
    DoubleClickConflict,
    DoubleClickEncoding,
    DoubleClickOpenFolder,
    About,
    Version,
    License,
    Project,
    ProjectLink,
}

/// 取文案。
pub fn t(language: LanguageSetting, key: Key) -> &'static str {
    match language {
        LanguageSetting::ZhCn => zh(key),
        LanguageSetting::En => en(key),
    }
}

fn zh(key: Key) -> &'static str {
    match key {
        Key::Open => "打开",
        Key::Extract => "解压到…",
        Key::Settings => "设置",
        Key::Back => "返回",
        Key::Appearance => "外观",
        Key::Browsing => "浏览",
        Key::Extraction => "解压",
        Key::Theme => "主题",
        Key::ThemeSystem => "跟随系统",
        Key::ThemeLight => "浅色",
        Key::ThemeDark => "深色",
        Key::Language => "语言",
        Key::LanguageZh => "中文",
        Key::LanguageEn => "English",
        Key::DefaultView => "默认目录视图",
        Key::ViewTree => "树",
        Key::ViewBrowser => "列表",
        Key::Conflict => "目标已存在时",
        Key::ConflictOverwrite => "覆盖",
        Key::ConflictSkip => "跳过",
        Key::EncodingAuto => "自动探测",
        Key::EncodingUtf8 => "UTF-8",
        Key::EncodingGbk => "GBK",
        Key::EncodingBig5 => "Big5",
        Key::EncodingShiftJis => "Shift-JIS",
        Key::EncodingCp437 => "CP437",
        Key::DefaultEncoding => "默认文件名编码",
        Key::DefaultEncodingHint => "对之后打开的压缩包生效。",
        Key::OpenFolderAfterExtract => "解压后打开目标文件夹",
        Key::OpenFolderAfterExtractHint => "对下一次解压生效。",
        Key::DoubleClick => "双击压缩包时",
        Key::DoubleClickHint => "在资源管理器里双击打开压缩包时执行什么。",
        Key::DefaultAction => "动作",
        Key::Destination => "目标路径模板",
        Key::DestinationHint => {
            "可用占位符：{archive_dir} {archive_name} {archive_stem} {user_downloads}"
        }
        Key::DoubleClickOpen => "打开列表",
        Key::DoubleClickExtractHere => "解压到当前文件夹",
        Key::DoubleClickExtractToFolder => "解压到独立文件夹",
        Key::DoubleClickAsk => "先询问",
        Key::DoubleClickNone => "什么都不做",
        Key::DoubleClickConflict => "双击解压时目标已存在",
        Key::DoubleClickEncoding => "双击解压时的文件名编码",
        Key::DoubleClickOpenFolder => "双击解压后打开目标文件夹",
        Key::About => "关于",
        Key::Version => "版本",
        Key::License => "开源许可",
        Key::Project => "项目",
        Key::ProjectLink => "在 GitHub 上查看",
    }
}

fn en(key: Key) -> &'static str {
    match key {
        Key::Open => "Open",
        Key::Extract => "Extract to…",
        Key::Settings => "Settings",
        Key::Back => "Back",
        Key::Appearance => "Appearance",
        Key::Browsing => "Browsing",
        Key::Extraction => "Extraction",
        Key::Theme => "Theme",
        Key::ThemeSystem => "Follow system",
        Key::ThemeLight => "Light",
        Key::ThemeDark => "Dark",
        Key::Language => "Language",
        Key::LanguageZh => "中文",
        Key::LanguageEn => "English",
        Key::DefaultView => "Default view",
        Key::ViewTree => "Tree",
        Key::ViewBrowser => "Browser",
        Key::Conflict => "When files already exist",
        Key::ConflictOverwrite => "Overwrite",
        Key::ConflictSkip => "Skip",
        Key::EncodingAuto => "Auto",
        Key::EncodingUtf8 => "UTF-8",
        Key::EncodingGbk => "GBK",
        Key::EncodingBig5 => "Big5",
        Key::EncodingShiftJis => "Shift-JIS",
        Key::EncodingCp437 => "CP437",
        Key::DefaultEncoding => "Default filename encoding",
        Key::DefaultEncodingHint => "Applies to archives you open from now on.",
        Key::OpenFolderAfterExtract => "Open the destination folder after extracting",
        Key::OpenFolderAfterExtractHint => "Applies to the next extraction.",
        Key::DoubleClick => "Double-click on an archive",
        Key::DoubleClickHint => "What ZexArch does when you open an archive from Explorer.",
        Key::DefaultAction => "Action",
        Key::Destination => "Destination template",
        Key::DestinationHint => {
            "Placeholders: {archive_dir} {archive_name} {archive_stem} {user_downloads}"
        }
        Key::DoubleClickOpen => "Open the archive",
        Key::DoubleClickExtractHere => "Extract here",
        Key::DoubleClickExtractToFolder => "Extract to a new folder",
        Key::DoubleClickAsk => "Ask first",
        Key::DoubleClickNone => "Do nothing",
        Key::DoubleClickConflict => "When files already exist on double-click",
        Key::DoubleClickEncoding => "Filename encoding on double-click",
        Key::DoubleClickOpenFolder => "Open the destination folder after a double-click extraction",
        Key::About => "About",
        Key::Version => "Version",
        Key::License => "License",
        Key::Project => "Project",
        Key::ProjectLink => "View on GitHub",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_core_labels() {
        assert_eq!(t(LanguageSetting::ZhCn, Key::Open), "打开");
        assert_eq!(t(LanguageSetting::En, Key::Extract), "Extract to…");
        assert_eq!(
            t(LanguageSetting::ZhCn, Key::DoubleClickExtractHere),
            "解压到当前文件夹"
        );
    }

    #[test]
    fn settings_labels_are_translated() {
        for key in [
            Key::DefaultEncodingHint,
            Key::DestinationHint,
            Key::ProjectLink,
        ] {
            assert!(!t(LanguageSetting::ZhCn, key).is_empty());
            assert!(!t(LanguageSetting::En, key).is_empty());
        }
    }
}
