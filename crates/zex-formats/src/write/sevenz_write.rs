//! 7z 写入。

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sevenz_rust2::encoder_options::Lzma2Options;
use sevenz_rust2::{ArchiveEntry, ArchiveWriter, NtTime};
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::MtimeKind;

use super::{ArchiveWriter as ZexArchiveWriter, CompressionLevel};

pub(crate) struct SevenZSink {
    writer: ArchiveWriter<File>,
}

impl SevenZSink {
    pub(crate) fn new(path: &Path, level: CompressionLevel) -> Result<Self, ArchiveError> {
        let mut writer = ArchiveWriter::create(path).map_err(sevenz_error)?;
        writer.set_content_methods(vec![Lzma2Options::from_level(level.level() as u32).into()]);
        writer.set_encrypt_header(false);
        Ok(Self { writer })
    }
}

impl ZexArchiveWriter for SevenZSink {
    fn add_dir(
        &mut self,
        path: &str,
        mtime: Option<(i64, MtimeKind)>,
    ) -> Result<(), ArchiveError> {
        let entry = archive_entry(path, mtime, true);
        self.writer
            .push_archive_entry::<std::io::Empty>(entry, None)
            .map(|_| ())
            .map_err(sevenz_error)
    }

    fn add_file(
        &mut self,
        path: &str,
        mtime: Option<(i64, MtimeKind)>,
        _size: u64,
        data: &mut dyn Read,
    ) -> Result<(), ArchiveError> {
        let entry = archive_entry(path, mtime, false);
        self.writer
            .push_archive_entry(entry, Some(data))
            .map(|_| ())
            .map_err(sevenz_error)
    }

    fn finish(self: Box<Self>) -> Result<(), ArchiveError> {
        let this = *self;
        this.writer
            .finish()
            .map(|_| ())
            .map_err(|error| ArchiveError::new(ErrorKind::Io, error.to_string()))
    }
}

fn archive_entry(
    path: &str,
    mtime: Option<(i64, MtimeKind)>,
    is_dir: bool,
) -> ArchiveEntry {
    let mut entry = if is_dir {
        ArchiveEntry::new_directory(path)
    } else {
        ArchiveEntry::new_file(path)
    };
    if let Some((seconds, _)) = mtime {
        if let Some(time) = nt_time(seconds) {
            entry.has_last_modified_date = true;
            entry.last_modified_date = time;
        }
    }
    entry
}

/// Unix 秒转 7z 的 FILETIME（100ns 单位，起点 1601）。
fn nt_time(seconds: i64) -> Option<NtTime> {
    let ticks = u64::try_from(seconds).ok()?.checked_mul(10_000_000)?;
    u64::from(NtTime::UNIX_EPOCH)
        .checked_add(ticks)
        .map(NtTime::new)
}

fn sevenz_error(error: sevenz_rust2::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}
