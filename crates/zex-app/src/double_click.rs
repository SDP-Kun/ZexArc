//! 双击压缩包的动作解析。
//!
//! 纯函数：不读设置、不做 IO。扩展名表与命令行识别共用一份；`tar.gz` 这类
//! 多段后缀按最长匹配优先于 `gz`。

use std::path::{Path, PathBuf};

use crate::settings::{ConflictSetting, DoubleClickAction, DoubleClickSettings, EncodingSetting};

/// 可识别的归档扩展名（不带前导点、小写）。
pub const ARCHIVE_EXTENSIONS: &[&str] = &[
    "tar.gz", "tar.bz2", "tar.xz", "tar.zst", "zip", "tar", "tgz", "gz", "bz2", "tbz2", "xz",
    "txz", "zst", "7z", "rar",
];

/// 按长度降序，保证 `tar.gz` 先于 `gz` 命中。
const EXTENSIONS_BY_LENGTH: &[&str] = &[
    "tar.bz2", "tar.zst", "tar.gz", "tar.xz", "tbz2", "tgz", "zip", "tar", "bz2", "txz", "zst",
    "rar", "7z", "gz", "xz",
];

/// 一次双击的解析结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleClickDecision {
    /// 需要执行的动作（`Ask` 表示执行前先确认）。
    pub action: DoubleClickAction,
    /// 解压目标；`Open` / `None` 时为 `None`。
    pub dest: Option<PathBuf>,
    pub conflict: ConflictSetting,
    pub encoding: EncodingSetting,
    pub open_folder_after: bool,
}

/// 解析双击动作。
///
/// `downloads` 为空或 `None` 时，`{user_downloads}` 回退到归档所在目录；
/// 模板为空时同样回退，保证解压目标始终是绝对路径。
pub fn resolve_double_click(
    settings: &DoubleClickSettings,
    archive: &Path,
    downloads: Option<&Path>,
) -> DoubleClickDecision {
    let action = archive_extension_key(archive)
        .and_then(|key| settings.overrides.get(&key))
        .map(|over| over.action)
        .unwrap_or(settings.default_action);
    // 旧配置里的 `none` 不再可选，升级后按「先询问」处理。
    let action = if action == DoubleClickAction::None {
        DoubleClickAction::Ask
    } else {
        action
    };

    let shared = DoubleClickDecision {
        action,
        dest: None,
        conflict: settings.params.conflict,
        encoding: settings.params.encoding,
        open_folder_after: settings.params.open_folder_after,
    };

    if matches!(action, DoubleClickAction::Open | DoubleClickAction::None) {
        return shared;
    }

    let dir = archive_dir(archive);
    let effective_downloads = downloads.filter(|path| !path.as_os_str().is_empty());
    let expanded = expand_destination(&settings.params.destination, archive, effective_downloads);
    let mut dest = if expanded.as_os_str().is_empty() {
        dir
    } else {
        expanded
    };

    if action == DoubleClickAction::ExtractToFolder {
        dest = dest.join(archive_stem(&archive_name(archive)));
    }

    DoubleClickDecision {
        dest: Some(dest),
        ..shared
    }
}

/// 展开目标模板。
///
/// 已知占位符：`{archive_dir}`、`{archive_name}`、`{archive_stem}`、
/// `{user_downloads}`；未知占位符原样保留，避免把写错的模板悄悄吞掉。
pub fn expand_destination(template: &str, archive: &Path, downloads: Option<&Path>) -> PathBuf {
    let dir = archive_dir(archive);
    let name = archive_name(archive);
    let stem = archive_stem(&name);
    let downloads = downloads
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.to_string_lossy().into_owned());

    let mut expanded = template.to_owned();
    expanded = expanded.replace("{archive_dir}", &dir.to_string_lossy());
    expanded = expanded.replace("{archive_name}", &name);
    expanded = expanded.replace("{archive_stem}", &stem);
    expanded = expanded.replace("{user_downloads}", &downloads);
    PathBuf::from(expanded)
}

/// 命中受支持后缀时返回它，否则返回最后一段扩展名；无点返回 `None`。
pub fn archive_extension_key(path: &Path) -> Option<String> {
    let name = archive_name(path).to_ascii_lowercase();
    for extension in EXTENSIONS_BY_LENGTH {
        if name.ends_with(&format!(".{extension}")) {
            return Some((*extension).to_owned());
        }
    }

    let dot = name.rfind('.')?;
    if dot > 0 {
        Some(name[dot + 1..].to_owned())
    } else {
        None
    }
}

/// 归档条目是否属于「运行前必须确认」的可执行类型。
///
/// 只检查最后一段的最后一个扩展名；`notes.exe.txt` 不算。Windows 会忽略
/// 文件名末尾的空格和点，这里同样先去掉再判断。
pub fn is_executable_entry(path: &str) -> bool {
    const EXECUTABLE_EXTENSIONS: &[&str] = &[
        "exe",
        "bat",
        "cmd",
        "com",
        "scr",
        "msi",
        "ps1",
        "vbs",
        "hta",
        "lnk",
        "js",
        "jse",
        "wsf",
        "wsh",
        "cpl",
        "msc",
        "pif",
        "application",
        "appref-ms",
        "reg",
        "vbe",
        "jar",
        "chm",
        "settingcontent-ms",
        "msix",
        "appx",
        "appxbundle",
        "msixbundle",
        "appinstaller",
    ];

    let trimmed = path.trim_end_matches(['/', '\\']);
    let name = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches([' ', '.']);
    let Some((_, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if extension.is_empty() {
        return false;
    }
    let extension = extension.to_ascii_lowercase();
    EXECUTABLE_EXTENSIONS.contains(&extension.as_str())
}

/// 路径是否带受支持的归档扩展名（大小写不敏感，按最长后缀匹配）。
pub fn is_supported_archive(path: &Path) -> bool {
    archive_extension_key(path).is_some_and(|key| ARCHIVE_EXTENSIONS.contains(&key.as_str()))
}

/// 去掉受支持的最大后缀；没有受支持后缀时只去掉最后一段扩展名。
fn archive_stem(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    for extension in EXTENSIONS_BY_LENGTH {
        if lower.ends_with(&format!(".{extension}")) {
            return name[..name.len() - extension.len() - 1].to_owned();
        }
    }

    match name.rfind('.') {
        Some(dot) if dot > 0 => name[..dot].to_owned(),
        _ => name.to_owned(),
    }
}

fn archive_dir(path: &Path) -> PathBuf {
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

fn archive_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::DoubleClickOverride;

    fn settings_with(action: DoubleClickAction) -> DoubleClickSettings {
        DoubleClickSettings {
            default_action: action,
            ..DoubleClickSettings::default()
        }
    }

    #[test]
    fn tar_gz_override_wins_over_gz() {
        let mut settings = settings_with(DoubleClickAction::ExtractHere);
        settings.overrides.insert(
            "tar.gz".into(),
            DoubleClickOverride {
                action: DoubleClickAction::Open,
            },
        );

        let decision = resolve_double_click(&settings, Path::new(r"C:\a\b.tar.gz"), None);

        assert_eq!(decision.action, DoubleClickAction::Open);
        assert_eq!(decision.dest, None);
    }

    #[test]
    fn expands_all_placeholders() {
        let out = expand_destination(
            r"{archive_dir}\out\{archive_stem}-{archive_name}",
            Path::new(r"C:\archives\sample.zip"),
            Some(Path::new(r"C:\Users\me\Downloads")),
        );

        assert_eq!(out, PathBuf::from(r"C:\archives\out\sample-sample.zip"));
    }

    #[test]
    fn user_downloads_falls_back_to_archive_dir() {
        let out = expand_destination("{user_downloads}", Path::new(r"C:\archives\a.7z"), None);

        assert_eq!(out, PathBuf::from(r"C:\archives"));
    }

    #[test]
    fn extract_to_folder_appends_the_stem() {
        let settings = settings_with(DoubleClickAction::ExtractToFolder);

        let decision = resolve_double_click(&settings, Path::new(r"C:\archives\sample.zip"), None);

        assert_eq!(decision.dest, Some(PathBuf::from(r"C:\archives\sample")));
    }

    #[test]
    fn extract_here_uses_the_destination_template() {
        let mut settings = settings_with(DoubleClickAction::ExtractHere);
        settings.params.destination = r"{archive_dir}\out".into();

        let decision = resolve_double_click(&settings, Path::new(r"C:\archives\sample.zip"), None);

        assert_eq!(decision.dest, Some(PathBuf::from(r"C:\archives\out")));
    }

    #[test]
    fn unknown_extension_uses_the_default_action() {
        let settings = settings_with(DoubleClickAction::ExtractHere);

        let decision = resolve_double_click(&settings, Path::new(r"C:\a\notes.txt"), None);

        assert_eq!(decision.action, DoubleClickAction::ExtractHere);
        assert_eq!(decision.dest, Some(PathBuf::from(r"C:\a")));
    }

    #[test]
    fn legacy_none_action_is_treated_as_ask() {
        let settings = settings_with(DoubleClickAction::None);

        let decision = resolve_double_click(&settings, Path::new(r"C:\a\sample.zip"), None);

        assert_eq!(decision.action, DoubleClickAction::Ask);
        assert!(decision.dest.is_some());
    }

    #[test]
    fn recognizes_supported_extensions_only() {
        assert!(is_supported_archive(Path::new("a.tar.gz")));
        assert!(is_supported_archive(Path::new("A.TAR.GZ")));
        assert!(is_supported_archive(Path::new("a.zip")));
        assert!(!is_supported_archive(Path::new("notes.txt")));
        assert!(!is_supported_archive(Path::new("README")));
    }

    #[test]
    fn detects_executables_by_the_last_extension() {
        assert!(is_executable_entry("setup.exe"));
        assert!(is_executable_entry("tools/run.EXE"));
        assert!(is_executable_entry("scripts/install.bat"));
        assert!(is_executable_entry(r"dir\thing.ps1"));
        assert!(is_executable_entry("link.lnk"));
        assert!(is_executable_entry("weird.exe. "));
        assert!(is_executable_entry("report.application"));
        assert!(!is_executable_entry("notes.exe.txt"));
        assert!(!is_executable_entry("folder.exe/readme.txt"));
        assert!(!is_executable_entry("README"));
        assert!(!is_executable_entry("archive.zip"));
        assert!(!is_executable_entry("dir/"));
    }
}
