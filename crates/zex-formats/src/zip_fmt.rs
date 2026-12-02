//! ZIP 读取器。
//!
//! ZIP 文件名以原始字节存储，可能使用 UTF-8（置位 EFS 标志）或本地代码页。
//! [`ZipReader::open`] 在打开时探测整批文件名的编码，[`ZipReader::entries`]
//! 逐个解码并用 [`ArcPath`] 校验路径，任何跳逸路径都会使列表失败。

use std::fs::File;
use std::io::Read;
use std::path::Path;

use zip::result::ZipError;
use zip::{HasZipMetadata, ZipArchive};

use zex_core::encoding::{decode_name, guess_encoding, Encoding};
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::path::ArcPath;
use zex_core::reader::ArchiveReader;
use zex_core::{Entry, MtimeKind};

/// 流式读取时使用的缓冲区大小。
const READ_BUFFER: usize = 64 * 1024;

/// 基于 `zip` crate 的 ZIP 读取器。
pub struct ZipReader {
    archive: ZipArchive<File>,
    encoding: Encoding,
}

impl ZipReader {
    /// 打开一个 ZIP 文件。
    ///
    /// 打开时完成文件名编码探测，因此 [`Self::detected_encoding`] 在任何
    /// `entries` 调用之前即可使用。`zip` crate 报告的打开错误一律视为
    /// [`ErrorKind::Corrupt`]，文件系统 I/O 错误视为 [`ErrorKind::Io`]。
    pub fn open(path: &Path) -> Result<Self, ArchiveError> {
        let file = File::open(path).map_err(io_error)?;
        let mut archive = ZipArchive::new(file)
            .map_err(|err| ArchiveError::new(ErrorKind::Corrupt, err.to_string()))?;
        let encoding = detect_encoding(&mut archive)?;
        Ok(Self { archive, encoding })
    }

    /// 返回打开时探测到的文件名编码。
    pub fn detected_encoding(&self) -> Encoding {
        self.encoding
    }

    /// 查找第一个解码后等于 `path` 的条目，返回其索引与加密标志。
    ///
    /// 按归档顺序线性扫描，不使用名称映射；因此不会因为自建哈希表而改变
    /// 条目顺序或掩盖同名条目（`zip` crate 自身对同名条目只暴露一个）。
    fn find_entry(&mut self, path: &ArcPath) -> Result<(usize, bool), ArchiveError> {
        for index in 0..self.archive.len() {
            let file = self.archive.by_index_raw(index).map_err(zip_error)?;
            let decoded = decode_name(file.name_raw(), self.encoding);
            let encrypted = file.encrypted();
            drop(file);
            if let Ok(candidate) = ArcPath::parse(&decoded) {
                if &candidate == path {
                    return Ok((index, encrypted));
                }
            }
        }
        Err(ArchiveError::new(ErrorKind::Corrupt, "entry not found").with_entry(path.as_str()))
    }
}

impl ArchiveReader for ZipReader {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> {
        let count = self.archive.len();
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let file = self.archive.by_index_raw(index).map_err(zip_error)?;
            let decoded = decode_name(file.name_raw(), self.encoding);
            let path = ArcPath::parse(&decoded).map_err(|error| {
                ArchiveError::new(ErrorKind::UnsafePath, format!("path rejected: {error:?}"))
                    .with_entry(String::from_utf8_lossy(file.name_raw()).into_owned())
            })?;
            let entry = Entry {
                path,
                size: file.size(),
                compressed: Some(file.compressed_size()),
                // DOS 时间没有时区，只是写入者本机的墙钟时间；按 UTC 读出
                // 保存原值，前端展示时同样按 UTC 渲染，避免二次偏移。
                mtime: file
                    .last_modified()
                    .and_then(|datetime| time::PrimitiveDateTime::try_from(datetime).ok())
                    .map(|time| time.assume_utc().unix_timestamp()),
                mtime_kind: MtimeKind::WallClock,
                is_dir: file.is_dir(),
                encrypted: file.encrypted(),
            };
            entries.push(entry);
        }
        Ok(entries)
    }

    fn read_entry(
        &mut self,
        path: &ArcPath,
        out: &mut dyn std::io::Write,
    ) -> Result<(), ArchiveError> {
        let (index, encrypted) = self.find_entry(path)?;
        if encrypted {
            return Err(ArchiveError::new(ErrorKind::Unsupported, "encrypted entry")
                .with_entry(path.as_str()));
        }

        let mut file = self.archive.by_index(index).map_err(zip_read_error)?;
        let mut buffer = vec![0u8; READ_BUFFER];
        loop {
            match file.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => out.write_all(&buffer[..read]).map_err(io_error)?,
                Err(error) => {
                    // 解压器把损坏 / 截断的 deflate 流报为 InvalidInput /
                    // UnexpectedEof，CRC 不匹配报为 InvalidData；都表示归档
                    // 数据损坏，而不是宿主 I/O 故障。写入 `out` 的失败仍归为 Io。
                    let kind = match error.kind() {
                        std::io::ErrorKind::InvalidData
                        | std::io::ErrorKind::InvalidInput
                        | std::io::ErrorKind::UnexpectedEof => ErrorKind::Corrupt,
                        _ => ErrorKind::Io,
                    };
                    return Err(
                        ArchiveError::new(kind, error.to_string()).with_entry(path.as_str())
                    );
                }
            }
        }
        Ok(())
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        let mut bytes = Vec::new();
        self.read_entry(path, &mut bytes)?;
        Ok(bytes)
    }
}

/// 探测整批文件名的编码。
///
/// 只要任一中央目录条目置位了 EFS（UTF-8）标志，就把该提示传给
/// [`guess_encoding`]；否则让它仅凭原始字节作确定性判断。
fn detect_encoding(archive: &mut ZipArchive<File>) -> Result<Encoding, ArchiveError> {
    let mut names = Vec::with_capacity(archive.len());
    let mut any_utf8_flag = false;
    for index in 0..archive.len() {
        let file = archive
            .by_index_raw(index)
            .map_err(|err| ArchiveError::new(ErrorKind::Corrupt, err.to_string()))?;
        names.push(file.name_raw().to_vec());
        any_utf8_flag |= file.get_metadata().is_utf8;
    }
    Ok(guess_encoding(&names, any_utf8_flag).0)
}

fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

/// 列表 / 查找阶段的 ZIP 错误：底层 I/O 单独归类，其余视为损坏。
fn zip_error(error: ZipError) -> ArchiveError {
    match error {
        ZipError::Io(io) => io_error(io),
        other => ArchiveError::new(ErrorKind::Corrupt, other.to_string()),
    }
}

/// 读取阶段的 ZIP 错误：不受支持的特性单独归类。
fn zip_read_error(error: ZipError) -> ArchiveError {
    match error {
        ZipError::Io(io) => io_error(io),
        ZipError::UnsupportedArchive(detail) => ArchiveError::new(ErrorKind::Unsupported, detail),
        other => ArchiveError::new(ErrorKind::Corrupt, other.to_string()),
    }
}
