//! 业务层：打开归档、列出条目。
//!
//! 本模块不依赖 Tauri，命令层只做 DTO 转换与线程调度。格式探测先读取文件
//! 头部 512 字节交给 [`zex_core::detect::detect`]；魔数无法识别时退回扩展名
//! （`.zip` / `.tar`），仍无法识别才返回 [`ErrorKind::Unsupported`]。

use std::fs::File;
use std::io::Read;
use std::path::Path;

use zex_core::detect::{detect, Format};
use zex_core::encoding::Encoding;
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::path::ArcPath;
use zex_core::reader::ArchiveReader;
use zex_core::Entry;
use zex_formats::tar_fmt::TarReader;
use zex_formats::zip_fmt::ZipReader;

/// 格式探测读取的文件头长度；tar 的 `ustar` 签名位于偏移 257。
const HEAD_LEN: usize = 512;

/// 归档列表结果。
#[derive(Debug, Clone, serde::Serialize)]
pub struct ArchiveListing {
    /// 归档文件路径（原样回显调用方传入的值）。
    pub path: String,
    /// 格式标识：`"zip"` 或 `"tar"`。
    pub format: String,
    /// 文件名编码标识：`"utf-8"`、`"gbk"`、`"big5"`、`"shift-jis"`、`"cp437"`。
    pub encoding: String,
    /// 按归档顺序排列的条目。
    pub entries: Vec<Entry>,
}

/// 已打开的归档读取器，保留格式与编码等元数据。
enum OpenedArchive {
    Zip(ZipReader),
    Tar(TarReader),
}

impl OpenedArchive {
    /// 返回稳定的格式标识。
    fn format(&self) -> &'static str {
        match self {
            Self::Zip(_) => "zip",
            Self::Tar(_) => "tar",
        }
    }

    /// 返回打开时探测到的文件名编码。
    fn encoding(&self) -> Encoding {
        match self {
            Self::Zip(reader) => reader.detected_encoding(),
            Self::Tar(reader) => reader.detected_encoding(),
        }
    }
}

impl ArchiveReader for OpenedArchive {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> {
        match self {
            Self::Zip(reader) => reader.entries(),
            Self::Tar(reader) => reader.entries(),
        }
    }

    fn read_entry(
        &mut self,
        path: &ArcPath,
        out: &mut dyn std::io::Write,
    ) -> Result<(), ArchiveError> {
        match self {
            Self::Zip(reader) => reader.read_entry(path, out),
            Self::Tar(reader) => reader.read_entry(path, out),
        }
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        match self {
            Self::Zip(reader) => reader.read_entry_bytes(path),
            Self::Tar(reader) => reader.read_entry_bytes(path),
        }
    }
}

/// 打开一个归档，返回统一的读取器接口。
pub fn open_reader(path: &Path) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
    Ok(Box::new(open_archive(path)?))
}

/// 列出归档中的全部条目及格式、编码信息。
pub fn list(path: &Path) -> Result<ArchiveListing, ArchiveError> {
    let mut archive = open_archive(path)?;
    let format = archive.format();
    let encoding = encoding_slug(archive.encoding());
    let entries = archive.entries()?;
    Ok(ArchiveListing {
        path: path.display().to_string(),
        format: format.to_owned(),
        encoding: encoding.to_owned(),
        entries,
    })
}

/// 按魔数打开归档；魔数无法识别时退回扩展名。
fn open_archive(path: &Path) -> Result<OpenedArchive, ArchiveError> {
    match detect_format(path)? {
        Format::Zip => ZipReader::open(path).map(OpenedArchive::Zip),
        Format::Tar => TarReader::open(path).map(OpenedArchive::Tar),
        other => Err(ArchiveError::new(
            ErrorKind::Unsupported,
            format!("unsupported format: {other:?}"),
        )),
    }
}

/// 探测归档格式：优先魔数，其次 `.zip` / `.tar` 扩展名。
fn detect_format(path: &Path) -> Result<Format, ArchiveError> {
    let file = File::open(path).map_err(io_error)?;
    let mut head_reader = file.take(HEAD_LEN as u64);
    let mut head = Vec::with_capacity(HEAD_LEN);
    head_reader.read_to_end(&mut head).map_err(io_error)?;

    if let Some(format) = detect(&head) {
        return Ok(format);
    }

    match extension(path).as_deref() {
        Some("zip") => Ok(Format::Zip),
        Some("tar") => Ok(Format::Tar),
        _ => Err(ArchiveError::new(
            ErrorKind::Unsupported,
            format!("unrecognized format: {}", path.display()),
        )),
    }
}

/// 取小写扩展名。
fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
}

/// 把编码枚举映射为前端使用的稳定标识。
fn encoding_slug(encoding: Encoding) -> &'static str {
    match encoding {
        Encoding::Utf8 => "utf-8",
        Encoding::Gbk => "gbk",
        Encoding::Big5 => "big5",
        Encoding::ShiftJis => "shift-jis",
        Encoding::Cp437 => "cp437",
    }
}

fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// 生成一个含 ASCII 与中文名的 ZIP：`readme.txt`、目录 `nested/`、
    /// `nested/中文.txt`，共 3 个条目。
    fn write_zip(path: &Path) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        zip.start_file("readme.txt", options).unwrap();
        zip.write_all(b"hello").unwrap();
        zip.add_directory("nested/", options).unwrap();
        zip.start_file("nested/中文.txt", options).unwrap();
        zip.write_all(b"world").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn lists_zip_entries_with_format_and_encoding() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("sample.zip");
        write_zip(&archive);

        let listing = list(&archive).unwrap();

        assert_eq!(listing.format, "zip");
        assert!(matches!(listing.encoding.as_str(), "utf-8" | "gbk"));
        assert_eq!(listing.entries.len(), 3);
        assert!(listing.entries[1].is_dir);
        assert_eq!(listing.entries[2].path.as_str(), "nested/中文.txt");
    }

    #[test]
    fn rejects_unknown_extension() {
        let dir = tempfile::tempdir().unwrap();
        let dot = dir.path().join("notes.dot");
        std::fs::write(&dot, b"not an archive").unwrap();

        let error = list(&dot).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Unsupported);
        assert!(error.entry.is_none());
    }

    #[test]
    fn falls_back_to_extension_when_magic_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        // 只有 2 字节，任何魔数都不可能命中；扩展名让流程进入 ZIP 读取器，
        // 由读取器报告归档损坏，而不是在探测阶段误报 Unsupported。
        let truncated = dir.path().join("truncated.zip");
        std::fs::write(&truncated, b"PK").unwrap();

        let error = list(&truncated).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Corrupt);
    }
}
