//! 归档打开与列表。
//!
//! 格式探测先读取文件头部交给 [`zex_core::detect::detect`]；魔数无法识别时
//! 退回扩展名（`.zip` / `.tar`），仍无法识别才返回 [`ErrorKind::Unsupported`]。

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use zex_core::detect::{detect, Format};
use zex_core::encoding::{Encoding, EncodingHint};
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::limits::Limits;
use zex_core::path::ArcPath;
use zex_core::progress::CancelToken;
use zex_core::reader::{ArchiveReader, EntrySink};
use zex_core::Entry;
use zex_formats::compressed_fmt::CompressedReader;
use zex_formats::rar_fmt::RarReader;
use zex_formats::sevenz_fmt::SevenZReader;
use zex_formats::tar_fmt::TarReader;
use zex_formats::zip_fmt::ZipReader;

/// 格式探测读取的文件头长度。
///
/// tar 的 `ustar` 签名位于偏移 257；ISO 9660 的主卷描述符 `CD001` 位于
/// `0x8001`，必须读到 `0x8006` 才能识别。ISO 目前没有读取器，探测出来只是
/// 为了让分派返回明确的 `Unsupported`，而不是「无法识别」。
const HEAD_LEN: usize = 0x8006;

/// 归档列表结果。
#[derive(Debug, Clone)]
pub struct ArchiveListing {
    /// 归档文件路径（原样回显调用方传入的值）。
    pub path: PathBuf,
    /// 格式标识：`"zip"`、`"tar"`、`"7z"`、`"rar"`、`"gzip"`、`"bzip2"`、
    /// `"xz"` 或 `"zstd"`。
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
    /// 压缩容器；同时保留外层算法的稳定标识（`gzip` / `bzip2` / `xz` /
    /// `zstd`），因为读取器本身不暴露算法。
    Compressed(CompressedReader, &'static str),
    SevenZ(SevenZReader),
    Rar(RarReader),
}

impl OpenedArchive {
    /// 返回稳定的格式标识。
    fn format(&self) -> &'static str {
        match self {
            Self::Zip(_) => "zip",
            Self::Tar(_) => "tar",
            Self::Compressed(_, format) => format,
            Self::SevenZ(_) => "7z",
            Self::Rar(_) => "rar",
        }
    }

    /// 返回打开时使用的文件名编码（覆盖时即覆盖值）。
    fn encoding(&self) -> Encoding {
        match self {
            Self::Zip(reader) => reader.detected_encoding(),
            Self::Tar(reader) => reader.detected_encoding(),
            Self::Compressed(reader, _) => reader.detected_encoding(),
            Self::SevenZ(reader) => reader.detected_encoding(),
            Self::Rar(reader) => reader.detected_encoding(),
        }
    }
}

impl ArchiveReader for OpenedArchive {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> {
        match self {
            Self::Zip(reader) => reader.entries(),
            Self::Tar(reader) => reader.entries(),
            Self::Compressed(reader, _) => reader.entries(),
            Self::SevenZ(reader) => reader.entries(),
            Self::Rar(reader) => reader.entries(),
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
            Self::Compressed(reader, _) => reader.read_entry(path, out),
            Self::SevenZ(reader) => reader.read_entry(path, out),
            Self::Rar(reader) => reader.read_entry(path, out),
        }
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        match self {
            Self::Zip(reader) => reader.read_entry_bytes(path),
            Self::Tar(reader) => reader.read_entry_bytes(path),
            Self::Compressed(reader, _) => reader.read_entry_bytes(path),
            Self::SevenZ(reader) => reader.read_entry_bytes(path),
            Self::Rar(reader) => reader.read_entry_bytes(path),
        }
    }

    fn supports_stream_entries(&self) -> bool {
        match self {
            Self::Zip(reader) => reader.supports_stream_entries(),
            Self::Tar(reader) => reader.supports_stream_entries(),
            Self::Compressed(reader, _) => reader.supports_stream_entries(),
            Self::SevenZ(reader) => reader.supports_stream_entries(),
            Self::Rar(reader) => reader.supports_stream_entries(),
        }
    }

    fn stream_entries(
        &mut self,
        sink: &mut dyn EntrySink,
        cancel: &CancelToken,
    ) -> Result<(), ArchiveError> {
        match self {
            Self::Zip(reader) => reader.stream_entries(sink, cancel),
            Self::Tar(reader) => reader.stream_entries(sink, cancel),
            Self::Compressed(reader, _) => reader.stream_entries(sink, cancel),
            Self::SevenZ(reader) => reader.stream_entries(sink, cancel),
            Self::Rar(reader) => reader.stream_entries(sink, cancel),
        }
    }
}

/// 列出归档中的全部条目及格式、编码信息。
///
/// `password` 用于解密：头加密（7z `-mhe` / RAR `-hp`）归档必须带密码才能
/// 解析条目表，内容加密的归档在读取条目时使用。`None` 与空字符串都按未提供
/// 处理；密码只在内存中传递，不持久化、不写日志、不进错误 detail。
///
/// `encoding` 是前端使用的稳定标识（`"auto"` / `"utf-8"` / `"gbk"` /
/// `"big5"` / `"shift-jis"` / `"cp437"`），`None` 与 `"auto"` 等价。
pub fn list_archive(
    path: &Path,
    password: Option<&str>,
    encoding: Option<&str>,
) -> Result<ArchiveListing, ArchiveError> {
    let hint = parse_encoding_slug(encoding)?;
    list_with_encoding(path, password, hint)
}

/// [`list_archive`] 的编码提示版本。
pub(crate) fn list_with_encoding(
    path: &Path,
    password: Option<&str>,
    encoding: EncodingHint,
) -> Result<ArchiveListing, ArchiveError> {
    let mut archive = open_archive(path, password, encoding)?;
    let format = archive.format();
    let used = encoding_slug(archive.encoding());
    let entries = archive.entries()?;
    Ok(ArchiveListing {
        path: path.to_path_buf(),
        format: format.to_owned(),
        encoding: used.to_owned(),
        entries,
    })
}

/// 打开读取器；解压路径必须用与列表相同的编码覆盖。
#[allow(dead_code)] // Task 2 的 run_extract 使用
pub(crate) fn open_reader_with_encoding(
    path: &Path,
    password: Option<&str>,
    encoding: EncodingHint,
) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
    Ok(Box::new(open_archive(path, password, encoding)?))
}

/// 按魔数打开归档；魔数无法识别时退回扩展名。
fn open_archive(
    path: &Path,
    password: Option<&str>,
    encoding: EncodingHint,
) -> Result<OpenedArchive, ArchiveError> {
    let format = detect_format(path)?;
    // 打开 / 列表阶段统一使用默认限额；UI 尚未暴露自定义 Limits。
    let limits = Limits::default();
    match format {
        Format::Zip => {
            ZipReader::open_with_encoding(path, password, encoding).map(OpenedArchive::Zip)
        }
        Format::Tar => TarReader::open_with_encoding(path, encoding).map(OpenedArchive::Tar),
        Format::Gzip => open_compressed(path, "gzip", &limits, encoding),
        Format::Bzip2 => open_compressed(path, "bzip2", &limits, encoding),
        Format::Xz => open_compressed(path, "xz", &limits, encoding),
        Format::Zstd => open_compressed(path, "zstd", &limits, encoding),
        Format::SevenZ => SevenZReader::open_with_encoding(path, &limits, password, encoding)
            .map(OpenedArchive::SevenZ),
        Format::Rar4 | Format::Rar5 => {
            RarReader::open_with_encoding(path, &limits, password, encoding).map(OpenedArchive::Rar)
        }
        // ISO / CAB / LZH 仍属规划中的格式；`Format` 目前只有 ISO 变体，
        // 其余未识别格式在 `detect_format` 阶段已按扩展名拒绝。
        Format::Iso => Err(ArchiveError::new(
            ErrorKind::Unsupported,
            format!("unsupported format: {:?}", Format::Iso),
        )),
    }
}

/// 打开压缩容器，并保留外层算法的稳定格式标识。
fn open_compressed(
    path: &Path,
    format: &'static str,
    limits: &Limits,
    encoding: EncodingHint,
) -> Result<OpenedArchive, ArchiveError> {
    CompressedReader::open_with_encoding(path, limits, encoding)
        .map(|reader| OpenedArchive::Compressed(reader, format))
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
pub fn encoding_slug(encoding: Encoding) -> &'static str {
    match encoding {
        Encoding::Utf8 => "utf-8",
        Encoding::Gbk => "gbk",
        Encoding::Big5 => "big5",
        Encoding::ShiftJis => "shift-jis",
        Encoding::Cp437 => "cp437",
    }
}

/// 把前端传入的编码标识解析为覆盖提示。
///
/// `None` 与 `"auto"` 表示自动探测；其余标识与 [`encoding_slug`] 的取值
/// 一一对应。无法识别的标识报 [`ErrorKind::Unsupported`]，绝不静默退回自动。
pub fn parse_encoding_slug(slug: Option<&str>) -> Result<EncodingHint, ArchiveError> {
    let Some(slug) = slug else {
        return Ok(EncodingHint::Auto);
    };
    let encoding = match slug {
        "auto" => return Ok(EncodingHint::Auto),
        "utf-8" => Encoding::Utf8,
        "gbk" => Encoding::Gbk,
        "big5" => Encoding::Big5,
        "shift-jis" => Encoding::ShiftJis,
        "cp437" => Encoding::Cp437,
        other => {
            return Err(ArchiveError::new(
                ErrorKind::Unsupported,
                format!("unknown encoding: {other}"),
            ))
        }
    };
    Ok(EncodingHint::Fixed(encoding))
}

fn io_error(error: std::io::Error) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn lists_zip_entries_with_reported_encoding() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.zip");
        make_zip(&path, &[("a.txt", b"hello"), ("dir/b.txt", b"world")]);

        let listing = list_archive(&path, None, None).unwrap();

        assert_eq!(listing.format, "zip");
        assert_eq!(listing.encoding, "utf-8");
        assert_eq!(listing.entries.len(), 2);
        assert_eq!(listing.path, path);
    }

    #[test]
    fn rejects_unknown_encoding_slug() {
        assert!(parse_encoding_slug(Some("latin-9")).is_err());
    }

    #[test]
    fn reports_gbk_override_from_fixture() {
        let archive = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testdata/encoding/gbk-flagged.zip");

        let listing = list_archive(&archive, None, Some("gbk")).unwrap();

        assert_eq!(listing.encoding, "gbk");
        assert_eq!(listing.entries[1].path.as_str(), "会议记录.docx");
    }
}
