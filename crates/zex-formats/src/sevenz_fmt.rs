//! 7z 读取器。
//!
//! 7z 把条目划分到若干「文件夹（folder）」中，同一文件夹里的条目共享一条
//! 压缩流，固体（solid）归档因此只能从头顺序解压。`sevenz-rust` 没有按条目
//! 随机访问的 API，所以 [`SevenZReader::read_entry`] 每次重新打开归档、从头
//! 扫描到目标条目；读取靠后的条目会付出解压前序条目的代价，复杂度和归档
//! 大小线性相关。
//!
//! 7z 文件名一律以 UTF-16 存储，库返回的 `String` 已经完成解码，因此
//! [`guess_encoding`] 看到的始终是合法 UTF-8，[`SevenZReader::detected_encoding`]
//! 固定返回 [`Encoding::Utf8`]。

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use sevenz_rust::{Archive, Error as SevenZError, Password, SevenZArchiveEntry, SevenZMethod};

use zex_core::encoding::{guess_encoding, Encoding};
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::path::ArcPath;
use zex_core::reader::ArchiveReader;
use zex_core::{Entry, MtimeKind};

/// 流式读取时使用的缓冲区大小。
const READ_BUFFER: usize = 64 * 1024;

/// 打开归档时缓存的条目元数据。
///
/// 7z 的头部可能压缩甚至加密，但只需要解析一次；条目内容在读取时重新打开
/// 归档顺序解压。
struct RawEntry {
    /// 库已从 UTF-16 解码出的条目名。
    name: String,
    /// 解压后的大小。
    size: u64,
    /// 压缩后的大小；固体块只有首个条目记录整块的 packed size，其余未知。
    compressed: Option<u64>,
    /// 修改时间（Unix 秒）。
    mtime: Option<i64>,
    /// 是否为目录。
    is_dir: bool,
    /// 条目是否有内容流；目录与空文件没有。
    has_stream: bool,
    /// 条目所在的文件夹是否使用 AES 加密。
    encrypted: bool,
}

/// 基于 `sevenz-rust` 的 7z 读取器。
pub struct SevenZReader {
    /// 归档文件路径，读取条目时据此重新打开。
    path: PathBuf,
    /// 文件名编码；7z 名称本身是 UTF-16，解码后恒为 UTF-8。
    encoding: Encoding,
    /// 打开时缓存的条目元数据。
    files: Vec<RawEntry>,
    /// 规范化路径 → `files` 下标；同名条目保留第一个。
    index: HashMap<ArcPath, usize>,
}

impl SevenZReader {
    /// 打开一个 7z 文件。
    ///
    /// 打开时完成文件头解析与文件名编码探测，因此
    /// [`Self::detected_encoding`] 在任何 `entries` 调用之前即可使用。解析 /
    /// 截断错误归为 [`ErrorKind::Corrupt`]，文件系统 I/O 错误归为
    /// [`ErrorKind::Io`]，加密头等当前不支持的特性归为
    /// [`ErrorKind::Unsupported`]。
    pub fn open(path: &Path) -> Result<Self, ArchiveError> {
        let archive =
            sevenz_rust::SevenZReader::open(path, Password::empty()).map_err(open_error)?;
        let metadata = archive.archive();

        let mut names = Vec::with_capacity(metadata.files.len());
        let mut files = Vec::with_capacity(metadata.files.len());
        let mut index = HashMap::with_capacity(metadata.files.len());
        for (position, file) in metadata.files.iter().enumerate() {
            names.push(file.name().as_bytes().to_vec());
            let encrypted = is_encrypted(metadata, position, file);
            if let Ok(path) = ArcPath::parse(file.name()) {
                index.entry(path).or_insert(files.len());
            }
            files.push(RawEntry {
                name: file.name().to_string(),
                size: file.size(),
                // 固体块只有第一个条目带整块的 packed size；其余条目没有
                // 独立的压缩后大小，按未知处理。
                compressed: (file.compressed_size > 0).then_some(file.compressed_size),
                mtime: file
                    .has_last_modified_date
                    .then(|| file.last_modified_date.to_unix_time()),
                is_dir: file.is_directory(),
                has_stream: file.has_stream(),
                encrypted,
            });
        }

        // 7z 的名称来自 UTF-16，转换后必然是正确的 UTF-8；这里仍走统一的
        // 探测入口，保持各格式的编码报告语义一致。
        let encoding = guess_encoding(&names, false).0;
        Ok(Self {
            path: path.to_path_buf(),
            encoding,
            files,
            index,
        })
    }

    /// 返回打开时探测到的文件名编码。
    ///
    /// 7z 文件名以 UTF-16 存储且由库解码，因此恒为 [`Encoding::Utf8`]。
    pub fn detected_encoding(&self) -> Encoding {
        self.encoding
    }
}

impl ArchiveReader for SevenZReader {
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
                    compressed: raw.compressed,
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
            // 密码支持属于后续 Wave；当前只要求列表能标记加密条目。
            return Err(ArchiveError::new(ErrorKind::Unsupported, "encrypted entry")
                .with_entry(path.as_str()));
        }
        if !raw.has_stream {
            // 目录与空文件都没有内容流，读取结果就是零字节。
            return Ok(());
        }

        // 7z 的条目按文件夹分块压缩，固体块内后面的条目依赖前面的解压输出，
        // 没有可用的随机访问 API。每次读取都重新打开归档并从头顺序扫描，
        // 靠后的条目需要先解压（并丢弃）之前的所有条目。
        let mut archive = sevenz_rust::SevenZReader::open(&self.path, Password::empty())
            .map_err(|error| open_error(error).with_entry(path.as_str()))?;

        let mut matched = false;
        let mut expected = 0u64;
        let mut written = 0u64;
        let mut failure: Option<ArchiveError> = None;
        archive
            .for_each_entries(|entry, reader| {
                if matched || failure.is_some() {
                    // 命中目标或已经失败后不再处理后续块；返回 false 让当前
                    // 文件夹立即停止。
                    return Ok(false);
                }
                let is_match =
                    ArcPath::parse(entry.name()).is_ok_and(|candidate| &candidate == path);
                if !is_match {
                    // 固体块内不能跳过前序条目，必须排空以推进共享解码流。
                    return match std::io::copy(reader, &mut std::io::sink()) {
                        Ok(_) => Ok(true),
                        Err(error) => {
                            failure = Some(read_io_error(&error).with_entry(path.as_str()));
                            Ok(false)
                        }
                    };
                }

                matched = true;
                expected = entry.size();
                match write_entry(reader, out) {
                    Ok(count) => written = count,
                    Err(error) => failure = Some(error.with_entry(path.as_str())),
                }
                Ok(false)
            })
            .map_err(|error| read_error(error).with_entry(path.as_str()))?;

        if let Some(error) = failure {
            return Err(error);
        }
        if !matched {
            return Err(not_found(path));
        }
        if written != expected {
            return Err(ArchiveError::new(
                ErrorKind::Corrupt,
                format!("entry data truncated: expected {expected} bytes, read {written}"),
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

/// 判断条目内容是否经过 AES 加密。
///
/// 加密是整个文件夹块的属性，`sevenz-rust` 不直接在条目上暴露加密标志，
/// 因此沿 stream map 找到条目所属文件夹并检查编码器链。没有内容流的条目
/// （目录、空文件）不属于任何需要解密的块。
fn is_encrypted(archive: &Archive, position: usize, file: &SevenZArchiveEntry) -> bool {
    if !file.has_stream() {
        return false;
    }
    let folder_index = archive
        .stream_map
        .file_folder_index
        .get(position)
        .copied()
        .flatten();
    let Some(folder) = folder_index.and_then(|index| archive.folders.get(index)) else {
        return false;
    };
    folder
        .coders
        .iter()
        .any(|coder| coder.decompression_method_id() == SevenZMethod::ID_AES256SHA256)
}

/// 把条目内容流写入 `out`，返回实际写出的字节数。
fn write_entry(reader: &mut dyn Read, out: &mut dyn std::io::Write) -> Result<u64, ArchiveError> {
    let mut buffer = vec![0u8; READ_BUFFER];
    let mut written = 0u64;
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return Ok(written),
            Ok(read) => {
                out.write_all(&buffer[..read]).map_err(io_error)?;
                written += read as u64;
            }
            Err(error) => return Err(read_io_error(&error)),
        }
    }
}

/// 未找到目标条目。
fn not_found(path: &ArcPath) -> ArchiveError {
    ArchiveError::new(ErrorKind::Corrupt, "entry not found").with_entry(path.as_str())
}

/// 底层 I/O 错误。
fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

/// 打开阶段的错误映射。
///
/// 文件打不开是 [`ErrorKind::Io`]；头部截断（`UnexpectedEof`）与 CRC / 结构
/// 校验失败是 [`ErrorKind::Corrupt`]；需要密码或使用尚未支持特性的归档是
/// [`ErrorKind::Unsupported`]；超出内存限制是 [`ErrorKind::LimitExceeded`]。
fn open_error(error: SevenZError) -> ArchiveError {
    let detail = error.to_string();
    match &error {
        SevenZError::Io(io, _) => io_or_truncated(io),
        SevenZError::FileOpen(io, _) => ArchiveError::new(ErrorKind::Io, io.to_string()),
        SevenZError::UnsupportedVersion { .. }
        | SevenZError::ExternalUnsupported
        | SevenZError::UnsupportedCompressionMethod(_)
        | SevenZError::PasswordRequired
        | SevenZError::MaybeBadPassword(_)
        | SevenZError::Unsupported(_) => ArchiveError::new(ErrorKind::Unsupported, detail),
        SevenZError::MaxMemLimited { .. } => ArchiveError::new(ErrorKind::LimitExceeded, detail),
        _ => ArchiveError::new(ErrorKind::Corrupt, detail),
    }
}

/// 读取阶段的错误映射。
fn read_error(error: SevenZError) -> ArchiveError {
    let detail = error.to_string();
    match &error {
        SevenZError::Io(io, _) => read_io_error(io),
        SevenZError::UnsupportedCompressionMethod(_)
        | SevenZError::PasswordRequired
        | SevenZError::MaybeBadPassword(_)
        | SevenZError::Unsupported(_) => ArchiveError::new(ErrorKind::Unsupported, detail),
        SevenZError::MaxMemLimited { .. } => ArchiveError::new(ErrorKind::LimitExceeded, detail),
        _ => ArchiveError::new(ErrorKind::Corrupt, detail),
    }
}

/// 把底层读取错误区分为截断 / 解码失败与真正的宿主 I/O 故障。
fn io_or_truncated(error: &std::io::Error) -> ArchiveError {
    match error.kind() {
        std::io::ErrorKind::UnexpectedEof
        | std::io::ErrorKind::InvalidData
        | std::io::ErrorKind::InvalidInput => {
            ArchiveError::new(ErrorKind::Corrupt, error.to_string())
        }
        _ => ArchiveError::new(ErrorKind::Io, error.to_string()),
    }
}

/// 解压流读取错误：解码器用 `Other` 报告 CRC 校验失败，用 EOF / 非法数据
/// 报告截断或损坏；只有其他类别才可能是真正的宿主 I/O 故障。
fn read_io_error(error: &std::io::Error) -> ArchiveError {
    match error.kind() {
        std::io::ErrorKind::Other
        | std::io::ErrorKind::UnexpectedEof
        | std::io::ErrorKind::InvalidData
        | std::io::ErrorKind::InvalidInput => {
            ArchiveError::new(ErrorKind::Corrupt, error.to_string())
        }
        _ => ArchiveError::new(ErrorKind::Io, error.to_string()),
    }
}
