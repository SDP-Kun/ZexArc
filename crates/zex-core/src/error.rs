//! 结构化错误模型。
//!
//! Rust 侧不返回面向用户的自然语言，UI 依据 [`ErrorKind`] 与 `entry` 查本地化文案；
//! [`ArchiveError::detail`] 只用于日志，不进入 UI。

use std::fmt;

/// 错误类别，UI 据此选择本地化文案。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ErrorKind {
    /// 密码错误。
    WrongPassword,
    /// 条目或归档头已加密，需要密码才能继续。
    PasswordRequired,
    /// 数据损坏或校验失败。
    Corrupt,
    /// 格式或特性不受支持。
    Unsupported,
    /// 路径不安全（穿越、绝对路径、保留名等）。
    UnsafePath,
    /// 底层 I/O 失败。
    Io,
    /// 用户取消。
    Cancelled,
    /// 超出资源限制。
    LimitExceeded,
}

/// 结构化错误：类别 + 可选条目 + 仅用于日志的细节。
#[derive(Debug)]
pub struct ArchiveError {
    pub kind: ErrorKind,
    pub entry: Option<String>,
    pub detail: String,
}

impl ArchiveError {
    /// 创建一个不带条目的错误。
    pub fn new(kind: ErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            entry: None,
            detail: detail.into(),
        }
    }

    /// 附加相关条目路径。
    pub fn with_entry(mut self, entry: impl Into<String>) -> Self {
        self.entry = Some(entry.into());
        self
    }
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)
    }
}

impl std::error::Error for ArchiveError {}
