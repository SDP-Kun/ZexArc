//! 归档内部路径的安全表示。

use std::path::{Path, PathBuf};

/// 归档内部路径的校验错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    /// 路径包含 `..` 段，可能逃逸目标目录。
    Traversal,
    /// 路径是绝对路径（含盘符或 UNC）。
    Absolute,
    /// 路径的任一段是 Windows 保留设备名。
    Reserved,
    /// 路径为空、只含分隔符、包含 NUL 或 `:`（ADS），
    /// 或有段以空格 / 点结尾。
    Invalid,
}

/// 已规范化、已校验的归档内部路径。
///
/// 始终使用 `/` 作为分隔符，且保证是相对路径、不含 `..`、`:`（ADS）
/// 与保留设备名，各段也不以空格或点结尾。
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize)]
pub struct ArcPath(String);

impl ArcPath {
    /// 解析并规范化一条归档内部路径。
    ///
    /// 规则依次为：拒绝 NUL / 空路径；把 `\` 统一成 `/`；拒绝绝对路径；
    /// 丢弃空段与 `.`，遇到 `..` 即拒绝；逐段拒绝 `:`（ADS）、Windows
    /// 保留设备名，以及以空格 / 点结尾的段。
    pub fn parse(raw: &str) -> Result<Self, PathError> {
        if raw.contains('\0') {
            return Err(PathError::Invalid);
        }
        // `bytes().all` 对空串返回 true，因此同时覆盖空串与全分隔符。
        if raw.bytes().all(|b| b == b'/' || b == b'\\') {
            return Err(PathError::Invalid);
        }

        let normalized = raw.replace('\\', "/");
        // 开头的 `/` 同时覆盖 UNC 路径（反斜杠规范化后以 `//` 开头）。
        if normalized.starts_with('/') || has_drive_prefix(&normalized) {
            return Err(PathError::Absolute);
        }

        let mut segments = Vec::new();
        for segment in normalized.split('/') {
            if matches!(segment, "" | ".") {
                continue;
            }
            if segment == ".." {
                return Err(PathError::Traversal);
            }
            // 保留名先于尾部空格 / 点判定，使 `CON.` 仍归类为 Reserved。
            if is_reserved(segment) {
                return Err(PathError::Reserved);
            }
            if segment.contains(':') {
                return Err(PathError::Invalid);
            }
            if segment.ends_with([' ', '.']) {
                return Err(PathError::Invalid);
            }
            segments.push(segment);
        }

        if segments.is_empty() {
            return Err(PathError::Invalid);
        }

        Ok(Self(segments.join("/")))
    }

    /// 返回规范化后的路径字符串。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 把归档内部路径逐段拼接到 `dest` 下。
    pub fn to_native(&self, dest: &Path) -> PathBuf {
        let mut path = dest.to_path_buf();
        for segment in self.0.split('/') {
            path.push(segment);
        }
        path
    }
}

fn has_drive_prefix(value: &str) -> bool {
    matches!(value.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic())
}

fn is_reserved(segment: &str) -> bool {
    // Windows 把第一个 `.` 之前的部分当作设备名，`NUL.tar.gz` 等价于 `NUL`。
    let name = segment
        .split_once('.')
        .map_or(segment, |(name, _extensions)| name);
    let upper = name.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(
            upper.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_relative_path() {
        assert_eq!(
            ArcPath::parse("docs/report.pdf").unwrap().as_str(),
            "docs/report.pdf"
        );
    }

    #[test]
    fn normalizes_backslashes_and_dot_segments() {
        assert_eq!(
            ArcPath::parse("./a\\b\\c.txt").unwrap().as_str(),
            "a/b/c.txt"
        );
    }

    #[test]
    fn rejects_parent_traversal() {
        assert_eq!(ArcPath::parse("../evil.txt"), Err(PathError::Traversal));
        assert_eq!(
            ArcPath::parse("a/../../evil.txt"),
            Err(PathError::Traversal)
        );
        assert_eq!(ArcPath::parse("a/./../evil.txt"), Err(PathError::Traversal));
    }

    #[test]
    fn rejects_absolute_paths() {
        assert_eq!(ArcPath::parse("/etc/passwd"), Err(PathError::Absolute));
        assert_eq!(
            ArcPath::parse("C:/Windows/evil.dll"),
            Err(PathError::Absolute)
        );
        assert_eq!(
            ArcPath::parse("\\\\server\\share\\x"),
            Err(PathError::Absolute)
        );
    }

    #[test]
    fn rejects_windows_reserved_names() {
        assert_eq!(ArcPath::parse("CON"), Err(PathError::Reserved));
        assert_eq!(ArcPath::parse("a/NUL.txt"), Err(PathError::Reserved));
        assert_eq!(ArcPath::parse("LPT9"), Err(PathError::Reserved));
    }

    #[test]
    fn rejects_reserved_name_in_middle_segment() {
        assert_eq!(ArcPath::parse("a/CON/b.txt"), Err(PathError::Reserved));
    }

    #[test]
    fn rejects_reserved_name_with_multiple_extensions() {
        assert_eq!(ArcPath::parse("NUL.tar.gz"), Err(PathError::Reserved));
    }

    #[test]
    fn rejects_com_name_with_multiple_extensions() {
        assert_eq!(ArcPath::parse("COM1.foo.bar"), Err(PathError::Reserved));
    }

    #[test]
    fn rejects_reserved_name_with_multiple_extensions_in_middle_segment() {
        assert_eq!(
            ArcPath::parse("a/NUL.tar.gz/b.txt"),
            Err(PathError::Reserved)
        );
    }

    #[test]
    fn rejects_ads_colon() {
        assert_eq!(ArcPath::parse("a.txt:hidden"), Err(PathError::Invalid));
    }

    #[test]
    fn rejects_trailing_dot_or_space() {
        assert_eq!(ArcPath::parse("a.txt."), Err(PathError::Invalid));
        assert_eq!(ArcPath::parse("a.txt "), Err(PathError::Invalid));
    }

    #[test]
    fn rejects_empty_and_nul() {
        assert_eq!(ArcPath::parse(""), Err(PathError::Invalid));
        assert_eq!(ArcPath::parse("a\0b"), Err(PathError::Invalid));
    }

    #[test]
    fn to_native_joins_under_destination() {
        let p = ArcPath::parse("a/b.txt").unwrap();
        assert_eq!(
            p.to_native(std::path::Path::new("C:/out")),
            std::path::PathBuf::from("C:/out/a/b.txt")
        );
    }
}
