//! 提取限额。

use crate::error::{ArchiveError, ErrorKind};

/// 解包过程中的资源限额。
///
/// 默认值面向普通归档：解压后总量 16 GiB、单条目压缩比 200、条目数 100 000。
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// 解压后累计字节数上限。
    pub max_total_bytes: u64,
    /// 单条目「解压大小 / 压缩大小」的上限。
    pub max_ratio: f64,
    /// 条目数量上限。
    pub max_entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_total_bytes: 16 * 1024 * 1024 * 1024,
            max_ratio: 200.0,
            max_entries: 100_000,
        }
    }
}

impl Limits {
    /// 校验下一个条目是否仍在限额内。
    ///
    /// `entries_so_far` 为已读条目数，`total_so_far` 为已累计的解压字节数，
    /// `entry_size` 为本条目解压后的大小（`None` 表示未知），`compressed`
    /// 为压缩后的大小。依次检查条目数、累计大小与压缩比，任一超限即返回
    /// [`ErrorKind::LimitExceeded`]。
    ///
    /// `entry_size` 为 `None` 时跳过声明值的大小与压缩比检查：单文件压缩流
    /// 在打开时无法廉价得知解压后大小，真正的上限由解包写入器按实际字节数
    /// 执行（见 `extract::EntryWriter`）。条目数检查与大小无关，始终执行。
    pub fn check_entry(
        &self,
        entries_so_far: usize,
        total_so_far: u64,
        entry_size: Option<u64>,
        compressed: Option<u64>,
    ) -> Result<(), ArchiveError> {
        if entries_so_far >= self.max_entries {
            return Err(ArchiveError::new(
                ErrorKind::LimitExceeded,
                format!("entries: {entries_so_far} >= {}", self.max_entries),
            ));
        }

        let Some(entry_size) = entry_size else {
            // 未知大小：声明值不可信，累计与压缩比都留到写入时按实际字节核对。
            return Ok(());
        };

        let total_after = total_so_far.saturating_add(entry_size);
        if total_after > self.max_total_bytes {
            return Err(ArchiveError::new(
                ErrorKind::LimitExceeded,
                format!("total_bytes: {total_after} > {}", self.max_total_bytes),
            ));
        }

        if let Some(compressed) = compressed.filter(|&bytes| bytes > 0) {
            let ratio = entry_size as f64 / compressed as f64;
            if ratio > self.max_ratio {
                return Err(ArchiveError::new(
                    ErrorKind::LimitExceeded,
                    format!("ratio: {ratio} > {}", self.max_ratio),
                ));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::CancelToken;

    #[test]
    fn default_limits_accept_normal_archive() {
        let l = Limits::default();
        assert!(l.check_entry(10, 1_000_000, Some(500), Some(400)).is_ok());
    }

    #[test]
    fn entry_count_limit_triggers() {
        let l = Limits {
            max_entries: 3,
            ..Default::default()
        };
        let err = l.check_entry(3, 0, Some(1), None).unwrap_err();
        assert_eq!(err.kind, ErrorKind::LimitExceeded);
    }

    #[test]
    fn total_size_limit_triggers() {
        let l = Limits {
            max_total_bytes: 100,
            ..Default::default()
        };
        assert!(l.check_entry(0, 90, Some(20), None).is_err());
    }

    #[test]
    fn ratio_limit_triggers() {
        let l = Limits {
            max_ratio: 10.0,
            ..Default::default()
        };
        assert!(l.check_entry(0, 0, Some(1_000), Some(1)).is_err());
    }

    #[test]
    fn unknown_size_skips_declared_size_and_ratio_checks() {
        let l = Limits {
            max_total_bytes: 100,
            max_ratio: 10.0,
            ..Default::default()
        };
        // 声明值不可信：累计大小与压缩比都留给写入阶段按实际字节核对。
        assert!(l.check_entry(0, 9_999, None, Some(1)).is_ok());
    }

    #[test]
    fn unknown_size_still_enforces_entry_count() {
        let l = Limits {
            max_entries: 3,
            ..Default::default()
        };
        let err = l.check_entry(3, 0, None, Some(1)).unwrap_err();
        assert_eq!(err.kind, ErrorKind::LimitExceeded);
    }

    #[test]
    fn cancel_token_is_sticky() {
        let t = CancelToken::new();
        assert!(t.check().is_ok());
        t.cancel();
        assert!(t.is_cancelled());
        assert_eq!(t.check().unwrap_err().kind, ErrorKind::Cancelled);
    }
}
