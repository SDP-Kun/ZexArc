//! 归档写入。
//!
//! 写入层只负责把调用方整理好的条目写进目标文件；路径校验、遍历、进度与
//! 取消都在 `zex-app` 的创建任务里完成。

use std::io::Read;
use std::path::Path;

use zex_core::error::ArchiveError;
use zex_core::MtimeKind;

mod sevenz_write;
mod tar_gz_write;
mod tar_write;
mod zip_write;

/// 可创建的归档格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Zip,
    TarGz,
    Tar,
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
    fn add_dir(&mut self, path: &str, mtime: Option<(i64, MtimeKind)>) -> Result<(), ArchiveError>;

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
        OutputFormat::Tar => Ok(Box::new(tar_write::TarSink::new(output)?)),
        OutputFormat::SevenZ => Ok(Box::new(sevenz_write::SevenZSink::new(output, level)?)),
    }
}

#[cfg(test)]
mod tests {
    use zex_core::path::ArcPath;
    use zex_core::reader::ArchiveReader;

    use super::{create_writer, CompressionLevel, OutputFormat};

    #[test]
    fn tar_writer_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("sample.tar");

        let mut writer = create_writer(&out, OutputFormat::Tar, CompressionLevel::Normal).unwrap();
        writer.add_dir("folder/", None).unwrap();
        writer
            .add_file("folder/hello.txt", None, 5, &mut &b"hello"[..])
            .unwrap();
        writer
            .add_file("中文.txt", None, 6, &mut "你好".as_bytes())
            .unwrap();
        writer.finish().unwrap();

        let mut reader = crate::tar_fmt::TarReader::open(&out).unwrap();
        let entries = reader.entries().unwrap();
        assert!(entries
            .iter()
            .any(|entry| entry.path.as_str() == "folder/hello.txt"));
        assert!(entries
            .iter()
            .any(|entry| entry.path.as_str() == "中文.txt"));

        let mut buf = Vec::new();
        reader
            .read_entry(&ArcPath::parse("folder/hello.txt").unwrap(), &mut buf)
            .unwrap();
        assert_eq!(buf, b"hello");
    }
}
