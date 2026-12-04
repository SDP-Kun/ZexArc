//! 启动参数：从命令行挑出要打开的归档，供首个实例与单实例回调共用。
//!
//! 只做「字符串 → 路径」的识别，不读设置、不做动作解析；动作由前端按
//! 用户设置决定（见 `src/lib/doubleClick.ts`）。

use std::path::Path;

/// 可识别的归档扩展名（不带前导点、小写）。
///
/// 与前端 `SUPPORTED_ARCHIVE_EXTENSIONS` 同集合。匹配只看「文件名是否以
/// `.<ext>` 结尾」，因此多段扩展名与单段扩展名的顺序无关：`a.tar.gz`
/// 同时命中 `tar.gz` 与 `gz`，只要命中任意一项就算受支持。
pub const ARCHIVE_EXTENSIONS: &[&str] = &[
    "tar.gz", "tar.bz2", "tar.xz", "tar.zst", "zip", "tar", "tgz", "gz", "bz2", "tbz2", "xz",
    "txz", "zst", "7z", "rar",
];

/// 路径是否带受支持的归档扩展名（大小写不敏感，按最长后缀匹配）。
///
/// 只看文件名后缀，不判断文件是否存在：命令行参数可能指向尚未创建的同名
/// 文件，存在性由 [`archive_from_args`] 单独检查。
pub fn is_supported_archive(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    ARCHIVE_EXTENSIONS
        .iter()
        .any(|extension| lower.ends_with(&format!(".{extension}")))
}

/// 从命令行参数里挑第一个「存在且受支持」的归档。
///
/// 跳过以 `-` 开头的开关与不存在的路径；多个归档只取第一个，其余静默忽略。
pub fn archive_from_args(args: impl Iterator<Item = String>) -> Option<String> {
    for arg in args {
        if arg.starts_with('-') {
            continue;
        }
        let path = Path::new(&arg);
        if path.is_file() && is_supported_archive(path) {
            return Some(arg);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn picks_the_first_existing_supported_archive() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("one.zip");
        let second = dir.path().join("two.tar.gz");
        std::fs::write(&first, b"x").unwrap();
        std::fs::write(&second, b"x").unwrap();

        let args = vec![first.display().to_string(), second.display().to_string()];
        assert_eq!(
            archive_from_args(args.into_iter()),
            Some(first.display().to_string())
        );
    }

    #[test]
    fn skips_flags_and_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.zip");
        std::fs::write(&real, b"x").unwrap();
        let missing = dir.path().join("missing.zip");

        let args = vec![
            "--help".to_owned(),
            "-v".to_owned(),
            missing.display().to_string(),
            real.display().to_string(),
        ];
        assert_eq!(
            archive_from_args(args.into_iter()),
            Some(real.display().to_string())
        );
    }

    #[test]
    fn matches_multi_part_extensions_and_ignores_case() {
        assert!(is_supported_archive(Path::new("a.tar.gz")));
        assert!(is_supported_archive(Path::new("A.TAR.GZ")));
        assert!(is_supported_archive(Path::new("a.tgz")));
        assert!(is_supported_archive(Path::new("a.zip")));
        assert!(is_supported_archive(Path::new("a.7z")));
        assert!(is_supported_archive(Path::new("a.rar")));
    }

    #[test]
    fn rejects_ordinary_files() {
        assert!(!is_supported_archive(Path::new("notes.txt")));
        assert!(!is_supported_archive(Path::new("README")));
        assert!(!is_supported_archive(Path::new("zex-arch.exe")));
    }
}
