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
    Encoding,
    EncodingAuto,
    EncodingUtf8,
    EncodingGbk,
    EncodingBig5,
    EncodingShiftJis,
    EncodingCp437,
    OpenFolderAfterExtract,
    DoubleClick,
    DefaultAction,
    Destination,
    DoubleClickOpen,
    DoubleClickExtractHere,
    DoubleClickExtractToFolder,
    DoubleClickAsk,
    DoubleClickNone,
    About,
    Version,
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
        Key::DefaultView => "默认视图",
        Key::ViewTree => "树",
        Key::ViewBrowser => "列表",
        Key::Conflict => "冲突策略",
        Key::ConflictOverwrite => "覆盖",
        Key::ConflictSkip => "跳过",
        Key::Encoding => "文件名编码",
        Key::EncodingAuto => "自动探测",
        Key::EncodingUtf8 => "UTF-8",
        Key::EncodingGbk => "GBK",
        Key::EncodingBig5 => "Big5",
        Key::EncodingShiftJis => "Shift-JIS",
        Key::EncodingCp437 => "CP437",
        Key::OpenFolderAfterExtract => "解压后打开文件夹",
        Key::DoubleClick => "双击压缩包",
        Key::DefaultAction => "默认动作",
        Key::Destination => "目标模板",
        Key::DoubleClickOpen => "打开列表",
        Key::DoubleClickExtractHere => "解压到当前文件夹",
        Key::DoubleClickExtractToFolder => "解压到独立文件夹",
        Key::DoubleClickAsk => "先询问",
        Key::DoubleClickNone => "忽略",
        Key::About => "关于",
        Key::Version => "版本",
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
        Key::ViewBrowser => "List",
        Key::Conflict => "Conflicts",
        Key::ConflictOverwrite => "Overwrite",
        Key::ConflictSkip => "Skip",
        Key::Encoding => "Filename encoding",
        Key::EncodingAuto => "Auto",
        Key::EncodingUtf8 => "UTF-8",
        Key::EncodingGbk => "GBK",
        Key::EncodingBig5 => "Big5",
        Key::EncodingShiftJis => "Shift-JIS",
        Key::EncodingCp437 => "CP437",
        Key::OpenFolderAfterExtract => "Open folder after extraction",
        Key::DoubleClick => "Double-click archive",
        Key::DefaultAction => "Default action",
        Key::Destination => "Destination template",
        Key::DoubleClickOpen => "Open list",
        Key::DoubleClickExtractHere => "Extract here",
        Key::DoubleClickExtractToFolder => "Extract to folder",
        Key::DoubleClickAsk => "Ask first",
        Key::DoubleClickNone => "Ignore",
        Key::About => "About",
        Key::Version => "Version",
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
}
