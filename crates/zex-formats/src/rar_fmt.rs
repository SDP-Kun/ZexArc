//! RAR 读取器。
//!
//! 基于 `unrar-rs`（UnRAR 引擎的 Rust 只读移植），同时支持 RAR4 与 RAR5。
//! 打开时由引擎解析文件头并缓存条目元数据；读取时重新打开归档，按缓存的
//! 成员序号定位目标。非固体条目可以直接解压；固体归档的成员共享同一份
//! 字典，引擎会先解压（并丢弃）目标之前的所有成员，因此读取靠后条目的
//! 代价与归档大小线性相关。
//!
//! RAR5 的文件名按规范是 UTF-8；RAR4 的名称也由 UnRAR 引擎解码为
//! [`String`]，因此 [`RarReader::detected_encoding`] 固定返回
//! [`Encoding::Utf8`]。路径统一交给 [`ArcPath::parse`]，由它把 RAR 使用的
//! `\` 规范化为 `/`，并拒绝穿越、绝对路径等不安全名称。
//!
//! 本模块只读：`unrar-rs` 不提供 writer，UnRAR 许可也禁止用它创建 RAR
//! 归档或重建 RAR 压缩算法。

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use unrar_rs::{RarArchive, RarError};

use zex_core::encoding::Encoding;
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::path::ArcPath;
use zex_core::reader::ArchiveReader;
use zex_core::{Entry, MtimeKind};

/// 打开归档时缓存的条目元数据。
struct RawEntry {
    /// 引擎给出的原始名称；RAR 内可能使用 `\` 分隔。
    name: String,
    /// 解压后的大小；多卷归档的成员在最终分卷头到达前可能未知。
    size: u64,
    /// `size` 是否由文件头明确给出。
    size_known: bool,
    /// 压缩后的大小。
    compressed: u64,
    /// 修改时间（Unix 秒）。
    mtime: Option<i64>,
    /// 是否为目录。
    is_dir: bool,
    /// 内容是否加密。
    encrypted: bool,
}

/// 基于 `unrar-rs` 的 RAR 读取器。
pub struct RarReader {
    /// 归档文件路径，读取条目时据此重新打开。
    path: PathBuf,
    /// 打开时缓存的条目元数据，顺序与归档中的成员序号一致。
    files: Vec<RawEntry>,
    /// 规范化路径 → `files` 下标；同名条目保留第一个。
    index: HashMap<ArcPath, usize>,
}

impl RarReader {
    /// 打开一个 RAR 文件。
    ///
    /// 打开时完成文件头解析，因此 [`Self::detected_encoding`] 在任何
    /// `entries` 调用之前即可使用。解析 / 截断 / 校验错误归为
    /// [`ErrorKind::Corrupt`]，文件系统 I/O 错误归为 [`ErrorKind::Io`]，
    /// 加密头等当前不支持的特性归为 [`ErrorKind::Unsupported`]。
    pub fn open(path: &Path) -> Result<Self, ArchiveError> {
        let file = File::open(path).map_err(io_error)?;
        let archive = RarArchive::open(file).map_err(rar_error)?;

        let mut files = Vec::with_capacity(archive.len());
        let mut index = HashMap::with_capacity(archive.len());
        for (position, member) in archive.entries().enumerate() {
            // 路径校验留给 `entries()`：与其它 reader 一致，遇到第一条不
            // 安全路径时让整个列表失败，而不是拒绝打开归档。
            if let Ok(parsed) = ArcPath::parse(&member.raw_name) {
                index.entry(parsed).or_insert(position);
            }
            files.push(RawEntry {
                name: member.raw_name,
                size: member.unpacked_size.unwrap_or(0),
                size_known: member.unpacked_size.is_some(),
                compressed: member.compressed_size,
                mtime: member.mtime.and_then(system_time_to_unix),
                is_dir: member.is_directory,
                encrypted: member.is_encrypted,
            });
        }

        Ok(Self {
            path: path.to_path_buf(),
            files,
            index,
        })
    }

    /// 返回打开时探测到的文件名编码。
    ///
    /// UnRAR 引擎把 RAR4 / RAR5 的文件名都解码成 [`String`]，因此路径始终
    /// 是合法 UTF-8，编码报告固定为 [`Encoding::Utf8`]。
    pub fn detected_encoding(&self) -> Encoding {
        Encoding::Utf8
    }
}

impl ArchiveReader for RarReader {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> {
        self.files
            .iter()
            .map(|raw| {
                let path = ArcPath::parse(&raw.name).map_err(|error| {
                    ArchiveError::new(ErrorKind::UnsafePath, format!("path rejected: {error:?}"))
                        .with_entry(raw.name.clone())
                })?;
                Ok(Entry {
                    path,
                    size: raw.size,
                    compressed: Some(raw.compressed),
                    mtime: raw.mtime,
                    mtime_kind: MtimeKind::Unix,
                    is_dir: raw.is_dir,
                    encrypted: raw.encrypted,
                })
            })
            .collect()
    }

    fn read_entry(
        &mut self,
        path: &ArcPath,
        out: &mut dyn std::io::Write,
    ) -> Result<(), ArchiveError> {
        let Some(&position) = self.index.get(path) else {
            return Err(not_found(path));
        };
        let raw = &self.files[position];
        if raw.encrypted {
            // 密码支持属于后续 Wave；这里必须在读取前拒绝，避免向引擎
            // 发起没有密码的解密尝试。
            return Err(ArchiveError::new(ErrorKind::Unsupported, "encrypted entry")
                .with_entry(path.as_str()));
        }
        if raw.is_dir {
            // 目录没有内容流，读取结果就是零字节。
            return Ok(());
        }

        // `unrar-rs` 的解压状态（固体字典等）随归档实例保存，不能跨条目
        // 复用；每次读取都重新打开归档。非固体归档按成员序号直接定位；
        // 固体归档中靠后的成员需要先解压并丢弃它之前的成员，代价与归档
        // 大小线性相关。
        let file =
            File::open(&self.path).map_err(|error| io_error(error).with_entry(path.as_str()))?;
        let mut archive =
            RarArchive::open(file).map_err(|error| rar_error(error).with_entry(path.as_str()))?;
        let entry = archive
            .by_index(position)
            .map_err(|error| rar_error(error).with_entry(path.as_str()))?;
        let written = entry
            .copy_to(out)
            .map_err(|error| rar_error(error).with_entry(path.as_str()))?;

        // 引擎默认校验 CRC；这里再核对文件头声明的大小，防止没有 CRC 的
        // 异常归档静默返回短数据。
        if raw.size_known && written != raw.size {
            return Err(ArchiveError::new(
                ErrorKind::Corrupt,
                format!(
                    "entry data truncated: expected {} bytes, read {written}",
                    raw.size
                ),
            )
            .with_entry(path.as_str()));
        }
        Ok(())
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        let mut bytes = Vec::new();
        self.read_entry(path, &mut bytes)?;
        Ok(bytes)
    }
}

/// 把 [`std::time::SystemTime`] 转换为 Unix 秒；早于纪元的时间为负数。
fn system_time_to_unix(time: std::time::SystemTime) -> Option<i64> {
    let (negative, duration) = match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => (false, duration),
        Err(error) => (true, error.duration()),
    };
    let seconds = i64::try_from(duration.as_secs()).ok()?;
    Some(if negative { -seconds } else { seconds })
}

/// 未找到目标条目。
fn not_found(path: &ArcPath) -> ArchiveError {
    ArchiveError::new(ErrorKind::Corrupt, "entry not found").with_entry(path.as_str())
}

/// 底层 I/O 错误。
fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

/// UnRAR 引擎错误的统一映射。
///
/// 读取阶段的错误已经按结构体类别区分；CRC / 头部 / 截断代表归档损坏，
/// 加密与尚未实现的压缩 / 加密特性归为不支持，资源上限归为超限。
fn rar_error(error: RarError) -> ArchiveError {
    let kind = match &error {
        RarError::Io(_) => ErrorKind::Io,
        RarError::UnsupportedFormat { .. }
        | RarError::EncryptedArchive
        | RarError::EncryptedMember { .. }
        | RarError::UnsupportedCompression { .. }
        | RarError::UnsupportedEncryption { .. }
        | RarError::UnsupportedEncryptionKdf { .. }
        | RarError::UnsupportedFilter { .. }
        | RarError::VolumeProviderRequired { .. }
        | RarError::ModificationRefused { .. }
        | RarError::UnsupportedLinkType { .. }
        | RarError::UnsafeLinkTarget { .. } => ErrorKind::Unsupported,
        RarError::InvalidPassword | RarError::WrongPassword { .. } => ErrorKind::WrongPassword,
        RarError::DictionaryTooLarge { .. }
        | RarError::ResourceLimit { .. }
        | RarError::AllocationFailed { .. }
        | RarError::WindowAllocatorFailed { .. } => ErrorKind::LimitExceeded,
        _ => ErrorKind::Corrupt,
    };
    ArchiveError::new(kind, error.to_string())
}
