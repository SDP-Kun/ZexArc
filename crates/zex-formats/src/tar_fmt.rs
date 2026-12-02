//! TAR 读取器。
//!
//! TAR 没有中央目录，条目按 512 字节块顺序排列，因此每次操作都从头重新扫描。
//! 文件名以原始字节存储，也没有 ZIP 的 UTF-8 标志；[`TarReader::open`] 扫描
//! 整批文件名探测编码，[`TarReader::entries`] 逐个解码并用 [`ArcPath`] 校验
//! 路径，任何跳逸路径都会使列表失败。

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use zex_core::encoding::{decode_name, guess_encoding, Encoding};
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::path::ArcPath;
use zex_core::reader::ArchiveReader;
use zex_core::{Entry, MtimeKind};

/// 流式读取时使用的缓冲区大小。
const READ_BUFFER: usize = 64 * 1024;

/// 基于 `tar` crate 的 TAR 读取器。
pub struct TarReader {
    file: File,
    encoding: Encoding,
}

impl TarReader {
    /// 打开一个 TAR 文件。
    ///
    /// 打开时完成文件名编码探测，因此 [`Self::detected_encoding`] 在任何
    /// `entries` 调用之前即可使用。`tar` crate 报告的解析 / 截断错误一律视为
    /// [`ErrorKind::Corrupt`]，文件系统 I/O 错误视为 [`ErrorKind::Io`]。
    pub fn open(path: &Path) -> Result<Self, ArchiveError> {
        let mut file = File::open(path).map_err(io_error)?;
        let encoding = detect_encoding(&mut file)?;
        Ok(Self { file, encoding })
    }

    /// 返回打开时探测到的文件名编码。
    pub fn detected_encoding(&self) -> Encoding {
        self.encoding
    }

    /// 把底层文件重置到归档起点。
    ///
    /// TAR 无法随机寻址单个条目，每个操作都必须从头顺序扫描，因此复用同一个
    /// 文件句柄前先回到位置 0。
    fn rewind(&mut self) -> Result<(), ArchiveError> {
        self.file.seek(SeekFrom::Start(0)).map_err(io_error)?;
        Ok(())
    }
}

impl ArchiveReader for TarReader {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> {
        let encoding = self.encoding;
        self.rewind()?;
        let mut archive = tar::Archive::new(&mut self.file);
        let mut entries = Vec::new();
        for entry in archive.entries().map_err(tar_error)? {
            let entry = entry.map_err(tar_error)?;
            let raw = entry.path_bytes();
            let decoded = decode_name(&raw, encoding);
            let header = entry.header();
            let is_dir = header.entry_type().is_dir();
            // GNU tar 用 `./` 表示归档根目录，规范化后是空路径，并不是可解包
            // 条目。仅对目录条目忽略；非目录条目出现同样的名字仍属非法路径。
            if is_dir && is_root_marker(&decoded) {
                continue;
            }
            let path = ArcPath::parse(&decoded).map_err(|error| {
                ArchiveError::new(ErrorKind::UnsafePath, format!("path rejected: {error:?}"))
                    .with_entry(String::from_utf8_lossy(&raw).into_owned())
            })?;
            entries.push(Entry {
                path,
                size: entry.size(),
                // TAR 本身不压缩条目，压缩发生在整个归档的外层容器上。
                compressed: None,
                mtime: header
                    .mtime()
                    .ok()
                    .and_then(|seconds| i64::try_from(seconds).ok()),
                mtime_kind: MtimeKind::Unix,
                is_dir,
                encrypted: false,
            });
        }
        Ok(entries)
    }

    fn read_entry(
        &mut self,
        path: &ArcPath,
        out: &mut dyn std::io::Write,
    ) -> Result<(), ArchiveError> {
        let encoding = self.encoding;
        self.rewind()?;
        let mut archive = tar::Archive::new(&mut self.file);
        for entry in archive.entries().map_err(tar_error)? {
            let mut entry = entry.map_err(tar_error)?;
            let is_match = {
                let decoded = decode_name(&entry.path_bytes(), encoding);
                ArcPath::parse(&decoded).is_ok_and(|candidate| &candidate == path)
            };
            if !is_match {
                continue;
            }

            // `tar` 在底层文件提前结束时只返回短读，不报错，因此额外核对
            // 实际写出的字节数，把截断的数据归类为 Corrupt。
            let expected = entry.size();
            let mut written = 0u64;
            let mut buffer = vec![0u8; READ_BUFFER];
            loop {
                match entry.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => {
                        out.write_all(&buffer[..read]).map_err(io_error)?;
                        written += read as u64;
                    }
                    Err(error) => return Err(tar_error(error).with_entry(path.as_str())),
                }
            }
            if written != expected {
                return Err(ArchiveError::new(
                    ErrorKind::Corrupt,
                    format!("entry data truncated: expected {expected} bytes, read {written}"),
                )
                .with_entry(path.as_str()));
            }
            return Ok(());
        }
        Err(ArchiveError::new(ErrorKind::Corrupt, "entry not found").with_entry(path.as_str()))
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        let mut bytes = Vec::new();
        self.read_entry(path, &mut bytes)?;
        Ok(bytes)
    }
}

/// 判断解码后的路径是否只由 `.` 与分隔符组成，即归档根目录的标记。
fn is_root_marker(path: &str) -> bool {
    path.split(['/', '\\'])
        .all(|segment| segment.is_empty() || segment == ".")
}

/// 探测整批文件名的编码。
///
/// TAR 没有 UTF-8 标志，一律让 [`guess_encoding`] 仅凭原始字节作确定性判断；
/// 全部为 ASCII 时即得到 [`Encoding::Utf8`]。
fn detect_encoding(file: &mut File) -> Result<Encoding, ArchiveError> {
    file.seek(SeekFrom::Start(0)).map_err(io_error)?;
    let mut archive = tar::Archive::new(file);
    let mut names = Vec::new();
    for entry in archive.entries().map_err(tar_error)? {
        let entry = entry.map_err(tar_error)?;
        names.push(entry.path_bytes().into_owned());
    }
    Ok(guess_encoding(&names, false).0)
}

/// 底层 I/O 错误。
fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

/// TAR 解析阶段的错误：`tar` crate 用 [`std::io::ErrorKind::Other`] 报告头部
/// 校验失败、字段时间戳非法与截断等归档数据问题，真正的宿主 I/O 错误则保留
/// 自身的错误类别。因此 Other（以及读取流时的截断类别）归为 Corrupt，其余
/// 归为 Io。
fn tar_error(error: std::io::Error) -> ArchiveError {
    match error.kind() {
        std::io::ErrorKind::Other
        | std::io::ErrorKind::InvalidData
        | std::io::ErrorKind::InvalidInput
        | std::io::ErrorKind::UnexpectedEof => {
            ArchiveError::new(ErrorKind::Corrupt, error.to_string())
        }
        _ => io_error(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zex_core::ArchiveReader;

    fn write_tar(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, *data).unwrap();
        }
        let bytes = builder.into_inner().unwrap();
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&bytes).unwrap();
        f
    }

    /// 追加一个名字为原始字节、类型可控的条目。
    fn append_raw(
        builder: &mut tar::Builder<Vec<u8>>,
        name: &[u8],
        data: &[u8],
        entry_type: tar::EntryType,
    ) {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_entry_type(entry_type);
        header.as_old_mut().name[..name.len()].copy_from_slice(name);
        header.set_cksum();
        builder.append(&header, data).unwrap();
    }

    #[test]
    fn lists_tar_entries() {
        let f = write_tar(&[("a.txt", b"aaa"), ("dir/b.txt", b"bb")]);
        let mut r = TarReader::open(f.path()).unwrap();
        let entries = r.entries().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path.as_str(), "a.txt");
        assert_eq!(entries[0].size, 3);
        assert_eq!(entries[1].path.as_str(), "dir/b.txt");
    }

    #[test]
    fn tar_mtime_is_unix() {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.set_mode(0o644);
        header.set_mtime(1_704_067_200);
        header.set_cksum();
        builder
            .append_data(&mut header, "a.txt", &b"x"[..])
            .unwrap();
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&builder.into_inner().unwrap()).unwrap();

        let mut r = TarReader::open(f.path()).unwrap();
        let entries = r.entries().unwrap();
        assert_eq!(entries[0].mtime, Some(1_704_067_200));
        assert_eq!(entries[0].mtime_kind, MtimeKind::Unix);
    }

    #[test]
    fn reads_tar_entry_bytes() {
        let f = write_tar(&[("a.txt", b"hello")]);
        let mut r = TarReader::open(f.path()).unwrap();
        assert_eq!(
            r.read_entry_bytes(&ArcPath::parse("a.txt").unwrap())
                .unwrap(),
            b"hello"
        );
    }

    #[test]
    fn traversal_entry_in_tar_is_rejected() {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.as_old_mut().name[..10].copy_from_slice(b"../evil.tx");
        header.set_cksum();
        builder.append(&header, &b"x"[..]).unwrap();
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&builder.into_inner().unwrap()).unwrap();

        let mut r = TarReader::open(f.path()).unwrap();
        assert!(matches!(r.entries(), Err(e) if e.kind == ErrorKind::UnsafePath));
    }

    #[test]
    fn root_directory_entry_is_skipped() {
        let mut builder = tar::Builder::new(Vec::new());
        append_raw(&mut builder, b"./", b"", tar::EntryType::Directory);
        append_raw(&mut builder, b"./a.txt", b"hi", tar::EntryType::Regular);
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&builder.into_inner().unwrap()).unwrap();

        let mut r = TarReader::open(f.path()).unwrap();
        let entries = r.entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path.as_str(), "a.txt");
        assert_eq!(
            r.read_entry_bytes(&ArcPath::parse("a.txt").unwrap())
                .unwrap(),
            b"hi"
        );
    }
}
