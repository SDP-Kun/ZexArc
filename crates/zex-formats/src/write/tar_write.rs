//! 纯 TAR 写入。

use std::fs::File;
use std::io::Read;
use std::path::Path;

use tar::{Builder, EntryType, Header};
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::MtimeKind;

use super::ArchiveWriter;

pub(crate) struct TarSink {
    builder: Builder<File>,
}

impl TarSink {
    pub(crate) fn new(path: &Path) -> Result<Self, ArchiveError> {
        let file = File::create(path).map_err(io_error)?;
        Ok(Self {
            builder: Builder::new(file),
        })
    }
}

impl ArchiveWriter for TarSink {
    fn add_dir(&mut self, path: &str, mtime: Option<(i64, MtimeKind)>) -> Result<(), ArchiveError> {
        let mut header = Header::new_gnu();
        header.set_entry_type(EntryType::Directory);
        header.set_mode(0o755);
        header.set_size(0);
        header.set_mtime(mtime_seconds(mtime));
        self.builder
            .append_data(&mut header, path, std::io::empty())
            .map_err(io_error)
    }

    fn add_file(
        &mut self,
        path: &str,
        mtime: Option<(i64, MtimeKind)>,
        size: u64,
        data: &mut dyn Read,
    ) -> Result<(), ArchiveError> {
        let mut header = Header::new_gnu();
        header.set_entry_type(EntryType::Regular);
        header.set_mode(0o644);
        header.set_size(size);
        header.set_mtime(mtime_seconds(mtime));

        let mut limited = data.take(size);
        self.builder
            .append_data(&mut header, path, &mut limited)
            .map_err(io_error)?;
        if limited.limit() != 0 {
            return Err(size_mismatch());
        }
        // 源文件在规划后变大时，多出的字节同样视为错误，避免静默截断。
        let mut probe = [0u8; 1];
        if limited.into_inner().read(&mut probe).map_err(io_error)? > 0 {
            return Err(size_mismatch());
        }
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<(), ArchiveError> {
        let file = self.builder.into_inner().map_err(io_error)?;
        file.sync_all().map_err(io_error)
    }
}

fn mtime_seconds(mtime: Option<(i64, MtimeKind)>) -> u64 {
    mtime.map_or(0, |(seconds, _)| seconds.max(0) as u64)
}

fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

fn size_mismatch() -> ArchiveError {
    ArchiveError::new(
        ErrorKind::Io,
        "source size changed while the archive was being written",
    )
}
