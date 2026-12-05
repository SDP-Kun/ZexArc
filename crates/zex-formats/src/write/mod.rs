//! 归档写入。
//!
//! 写入层只负责把调用方整理好的条目写进目标文件；路径校验、遍历、进度与
//! 取消都在 `zex-app` 的创建任务里完成。

use std::io::Read;
use std::path::Path;

use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::MtimeKind;

mod tar_gz_write;
mod zip_write;

/// 可创建的归档格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Zip,
    TarGz,
    SevenZ,
}

/// 压缩级别，三档固定映射到各后端的 1 / 6 / 9。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionLevel {
    Fast,
    Normal,
    Max,
}

impl CompressionLevel {
    /// 后端使用的 0-9 级别。
    pub(crate) fn level(self) -> i64 {
        match self {
            Self::Fast => 1,
            Self::Normal => 6,
            Self::Max => 9,
        }
    }
}

/// 一个正在写入的归档。
pub trait ArchiveWriter {
    /// 写入目录条目；`path` 以 `/` 结尾。
    fn add_dir(&mut self, path: &str, mtime: Option<(i64, MtimeKind)>)
        -> Result<(), ArchiveError>;

    /// 写入文件条目；`size` 是解压后的字节数，`data` 必须恰好提供这么多字节。
    fn add_file(
        &mut self,
        path: &str,
        mtime: Option<(i64, MtimeKind)>,
        size: u64,
        data: &mut dyn Read,
    ) -> Result<(), ArchiveError>;

    /// 结束写入并落盘。
    fn finish(self: Box<Self>) -> Result<(), ArchiveError>;
}

/// 打开一个写入器。
pub fn create_writer(
    output: &Path,
    format: OutputFormat,
    level: CompressionLevel,
) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
    match format {
        OutputFormat::Zip => Ok(Box::new(zip_write::ZipSink::new(output, level)?)),
        OutputFormat::TarGz => Ok(Box::new(tar_gz_write::TarGzSink::new(output, level)?)),
        OutputFormat::SevenZ => Err(ArchiveError::new(
            ErrorKind::Unsupported,
            "archive writing is not implemented for this format yet",
        )),
    }
}
