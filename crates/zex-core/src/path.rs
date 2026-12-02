//! 归档内部路径的安全表示。

use std::path::{Path, PathBuf};

/// 归档内部路径的校验错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    /// 路径包含 `..` 段，可能逃逸目标目录。
    Traversal,
    /// 路径是绝对路径（含盘符或 UNC）。
    Absolute,
    /// 路径的末段是 Windows 保留设备名。
    Reserved,
    /// 路径为空、只含分隔符或包含 NUL。
    Invalid,
}

/// 已规范化、已校验的归档内部路径。
///
/// 始终使用 `/` 作为分隔符，且保证是相对路径、不含 `..` 与保留设备名。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ArcPath(String);

impl ArcPath {
    /// 解析并规范化一条归档内部路径。
    ///
    /// 规则依次为：拒绝 NUL / 空路径；把 `\` 统一成 `/`；拒绝绝对路径；
    /// 丢弃空段与 `.`，遇到 `..` 即拒绝；拒绝 Windows 保留设备名。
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
            match segment {
                "" | "." => {}
                ".." => return Err(PathError::Traversal),
                other => segments.push(other),
            }
        }

        let last = segments.last().ok_or(PathError::Invalid)?;
        let stem = last
            .rsplit_once('.')
            .map_or(*last, |(stem, _extension)| stem);
        if is_reserved(stem) {
            return Err(PathError::Reserved);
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

fn is_reserved(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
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
