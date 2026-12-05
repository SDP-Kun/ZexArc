//! ZIP 写入。

use std::fs::File;
use std::io::Read;
use std::path::Path;

use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::MtimeKind;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::{ArchiveWriter, CompressionLevel};

pub(crate) struct ZipSink {
    writer: ZipWriter<File>,
    level: i64,
}

impl ZipSink {
    pub(crate) fn new(path: &Path, level: CompressionLevel) -> Result<Self, ArchiveError> {
        let file = File::create(path).map_err(io_error)?;
        Ok(Self {
            writer: ZipWriter::new(file),
            level: level.level(),
        })
    }

    fn options(&self) -> SimpleFileOptions {
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(self.level))
    }
}

impl ArchiveWriter for ZipSink {
    fn add_dir(
        &mut self,
        path: &str,
        mtime: Option<(i64, MtimeKind)>,
    ) -> Result<(), ArchiveError> {
        let options = mtime
            .and_then(zip_datetime)
            .map_or_else(|| self.options(), |time| self.options().last_modified_time(time));
        self.writer
            .add_directory(path, options)
            .map(|_| ())
            .map_err(zip_error)
    }

    fn add_file(
        &mut self,
        path: &str,
        mtime: Option<(i64, MtimeKind)>,
        _size: u64,
        data: &mut dyn Read,
    ) -> Result<(), ArchiveError> {
        let options = mtime
            .and_then(zip_datetime)
            .map_or_else(|| self.options(), |time| self.options().last_modified_time(time));
        self.writer
            .start_file(path, options)
            .map_err(zip_error)?;
        std::io::copy(data, &mut self.writer).map_err(io_error)?;
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<(), ArchiveError> {
        self.writer.finish().map(|_| ()).map_err(zip_error)
    }
}

/// ZIP 的 DOS 时间；`WallClock` 原样写入，`Unix` 先转本地墙钟。
fn zip_datetime((seconds, kind): (i64, MtimeKind)) -> Option<zip::DateTime> {
    let utc = time::OffsetDateTime::from_unix_timestamp(seconds).ok()?;
    let local = match kind {
        MtimeKind::WallClock => utc,
        MtimeKind::Unix => {
            let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
            utc.to_offset(offset)
        }
    };
    zip::DateTime::try_from(local).ok()
}

fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

fn zip_error(error: zip::result::ZipError) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}
