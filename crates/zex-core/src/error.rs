//! 结构化错误模型。
//!
//! Rust 侧不返回面向用户的自然语言，UI 依据 [`ErrorKind`] 与 `entry` 查本地化文案；
//! [`ArchiveError::detail`] 只用于日志，不进入 UI。

use std::fmt;

/// 错误类别，UI 据此选择本地化文案。
///
/// # 密码类错误的分流决策表
///
/// 由「是否提供了密码」与「格式是否自带口令验证信号」共同决定，三类语义
/// （`PasswordRequired` / `WrongPassword` / `Corrupt`）互斥：
///
/// | 场景 | 类别 |
/// |---|---|
/// | 加密内容（条目或归档头）+ 未提供密码 | [`PasswordRequired`] |
/// | 提供密码 + 口令验证失败 | [`WrongPassword`] |
/// | 提供密码 + 解密后完整性失败，格式**没有**口令验证信号 | [`WrongPassword`] |
/// | 提供密码 + 解密后完整性失败，格式的口令验证信号已通过 | [`Corrupt`] |
/// | 未加密内容 / 归档结构损坏 | [`Corrupt`] |
///
/// **口令验证信号一览**（信号 = 格式在解密开始前就能确认密码正确）：
///
/// - **有**：ZIP AE-1 / AE-2（2 字节 password verification value，解密前
///   检查，65535/65536 置信）；RAR5（password check value，解密前检查，
///   错密码被引擎以 `WrongPassword { .. }` 精确拦截）。
/// - **无**：ZipCrypto（PKZIP CRC 检查仅约 1/256 强度，假阳性必然落到
///   CRC / 解码阶段）；RAR4（无验证值）；7z AES-256（SHA-256 是数据完整性
///   校验而非口令验证，`MaybeBadPassword` 即该模糊的承认）。这些格式下
///   「错密码」与「密文损坏」在解密后不可区分，统一报 [`WrongPassword`]，
///   不做格式无法支持的区分。
/// - 已知局限：RAR5 理论上可省略 password check value，此时错密码会落进
///   「完整性失败」一档被报成 [`Corrupt`]；格式本身无法区分。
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
