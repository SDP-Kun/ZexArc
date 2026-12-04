//! 「用默认程序打开归档内文件」使用的临时目录。
//!
//! 目录放在 `%LOCALAPPDATA%\ZexArch\cache\open` 下；每次打开使用唯一子目录，
//! 避免不同条目或不同实例互相覆盖。启动时清理超过 7 天的旧目录。

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 打开缓存根目录。
pub fn open_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("ZexArch")
        .join("open")
}

/// 在缓存根目录下创建一个唯一子目录。
pub fn unique_open_dir() -> std::io::Result<PathBuf> {
    unique_open_dir_in(&open_cache_dir())
}

/// 在指定根目录下创建一个唯一子目录；测试可传入临时目录。
pub fn unique_open_dir_in(base: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(base)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for attempt in 0..100u32 {
        let path = base.join(format!("{}-{stamp}-{attempt}", std::process::id()));
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not create a unique open directory",
    ))
}

/// 删除超过 `max_age` 的打开缓存目录；失败静默忽略。
pub fn cleanup_open_cache(max_age: Duration) {
    cleanup_open_cache_in(&open_cache_dir(), max_age);
}

/// 在指定根目录下清理旧目录；测试可传入临时目录。
pub fn cleanup_open_cache_in(base: &Path, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
        let age = now.duration_since(modified).unwrap_or_default();
        if age > max_age {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_distinct_directories() {
        let dir = tempfile::tempdir().unwrap();

        let first = unique_open_dir_in(dir.path()).unwrap();
        let second = unique_open_dir_in(dir.path()).unwrap();

        assert!(first.is_dir());
        assert!(second.is_dir());
        assert_ne!(first, second);
    }

    #[test]
    fn removes_only_directories_older_than_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        let fresh = dir.path().join("fresh");
        std::fs::create_dir(&old).unwrap();
        std::fs::create_dir(&fresh).unwrap();
        let file = dir.path().join("keep.txt");
        std::fs::write(&file, b"x").unwrap();

        cleanup_open_cache_in(dir.path(), Duration::from_secs(0));

        assert!(!old.exists());
        assert!(!fresh.exists());
        assert!(file.exists());
    }
}
