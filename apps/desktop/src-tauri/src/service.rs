//! 业务层：打开归档、列出条目。
//!
//! 本模块不依赖 Tauri，命令层只做 DTO 转换与线程调度。格式探测先读取文件
//! 头部交给 [`zex_core::detect::detect`]；魔数无法识别时退回扩展名
//! （`.zip` / `.tar`），仍无法识别才返回 [`ErrorKind::Unsupported`]。

use std::fs::File;
use std::io::Read;
use std::path::Path;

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
#[derive(Debug, Clone, serde::Serialize)]
pub struct ArchiveListing {
    /// 归档文件路径（原样回显调用方传入的值）。
    pub path: String,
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

/// 打开一个归档，返回统一的读取器接口。
///
/// `password` 用于解密：头加密（7z `-mhe` / RAR `-hp`）归档必须带密码才能
/// 解析条目表，内容加密的归档在读取条目时使用。`None` 与空字符串都按未提供
/// 处理；密码只在内存中传递，不持久化、不写日志、不进错误 detail。
///
/// 文件名编码未覆盖（[`EncodingHint::Auto`]）；需要手动覆盖时用
/// [`open_reader_with_encoding`]。
pub fn open_reader(
    path: &Path,
    password: Option<&str>,
) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
    open_reader_with_encoding(path, password, EncodingHint::Auto)
}

/// [`open_reader`] 的编码覆盖版本。
///
/// `encoding` 为 [`EncodingHint::Fixed`] 时，读取器用指定编码解码文件名，
/// [`OpenedArchive::encoding`] 报告覆盖值。解压路径必须用与列表相同的
/// 覆盖打开读取器，否则两套解码结果会让条目找不到或落盘乱码。
pub fn open_reader_with_encoding(
    path: &Path,
    password: Option<&str>,
    encoding: EncodingHint,
) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
    Ok(Box::new(open_archive(path, password, encoding)?))
}

/// 列出归档中的全部条目及格式、编码信息。
///
/// `password` 的语义同 [`open_reader`]。
pub fn list(path: &Path, password: Option<&str>) -> Result<ArchiveListing, ArchiveError> {
    list_with_encoding(path, password, EncodingHint::Auto)
}

/// [`list`] 的编码覆盖版本。
///
/// `encoding` 为 [`EncodingHint::Fixed`] 时条目名按指定编码解码，
/// [`ArchiveListing::encoding`] 报告实际使用的编码（覆盖时即覆盖值），
/// 便于 UI 回显。
pub fn list_with_encoding(
    path: &Path,
    password: Option<&str>,
    encoding: EncodingHint,
) -> Result<ArchiveListing, ArchiveError> {
    let mut archive = open_archive(path, password, encoding)?;
    let format = archive.format();
    let used = encoding_slug(archive.encoding());
    let entries = archive.entries()?;
    Ok(ArchiveListing {
        path: path.display().to_string(),
        format: format.to_owned(),
        encoding: used.to_owned(),
        entries,
    })
}

/// 按魔数打开归档；魔数无法识别时退回扩展名。
fn open_archive(
    path: &Path,
    password: Option<&str>,
    encoding: EncodingHint,
) -> Result<OpenedArchive, ArchiveError> {
    let format = detect_format(path)?;
    // 打开 / 列表阶段统一使用默认限额；命令层尚未暴露自定义 Limits。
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
fn encoding_slug(encoding: Encoding) -> &'static str {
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
/// 一一对应（`"utf-8"` / `"gbk"` / `"big5"` / `"shift-jis"` / `"cp437"`）。
/// 无法识别的标识报 [`ErrorKind::Unsupported`]，绝不静默退回自动。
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

        let listing = list(&archive, None).unwrap();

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

        let error = list(&dot, None).unwrap_err();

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

        let error = list(&truncated, None).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Corrupt);
    }

    /// gzip 压缩。
    fn gzip(data: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    /// bzip2 压缩。
    fn bzip2(data: &[u8]) -> Vec<u8> {
        let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    /// xz 压缩。
    fn xz(data: &[u8]) -> Vec<u8> {
        let mut encoder = xz2::write::XzEncoder::new(Vec::new(), 6);
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    /// zstd 压缩。
    fn zstd(data: &[u8]) -> Vec<u8> {
        let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), 3).unwrap();
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    /// 生成 gzip 压缩的 TAR：`readme.txt` 与 `nested/中文.txt`。
    fn write_tar_gz(path: &Path) {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, data) in [
            ("readme.txt", &b"hello"[..]),
            ("nested/中文.txt", &b"world"[..]),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, data).unwrap();
        }
        std::fs::write(path, gzip(&builder.into_inner().unwrap())).unwrap();
    }

    /// 生成普通 7z：`readme.txt` 与 `nested/中文.txt`。
    fn write_7z(path: &Path) {
        let mut writer =
            sevenz_rust2::ArchiveWriter::new(std::io::Cursor::new(Vec::new())).unwrap();
        for (name, data) in [
            ("readme.txt", &b"hello"[..]),
            ("nested/中文.txt", &b"world"[..]),
        ] {
            writer
                .push_archive_entry(
                    sevenz_rust2::ArchiveEntry::new_file(name),
                    Some(std::io::Cursor::new(data.to_vec())),
                )
                .unwrap();
        }
        std::fs::write(path, writer.finish().unwrap().into_inner()).unwrap();
    }

    /// 仓库根目录下的 RAR 测试夹具。
    fn rar_fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../testdata/rar")
            .join(name)
    }

    #[test]
    fn lists_tar_gz_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("bundle.tar.gz");
        write_tar_gz(&archive);

        let listing = list(&archive, None).unwrap();

        assert_eq!(listing.format, "gzip");
        assert_eq!(listing.encoding, "utf-8");
        assert_eq!(
            listing
                .entries
                .iter()
                .map(|entry| entry.path.as_str())
                .collect::<Vec<_>>(),
            ["readme.txt", "nested/中文.txt"]
        );
        assert_eq!(listing.entries[1].size, Some(5));

        let mut reader = open_reader(&archive, None).unwrap();
        assert_eq!(
            reader
                .read_entry_bytes(&ArcPath::parse("nested/中文.txt").unwrap())
                .unwrap(),
            b"world"
        );
    }

    #[test]
    fn lists_single_file_compressed_streams() {
        let dir = tempfile::tempdir().unwrap();
        let payload = b"hello compressed stream";

        for (file_name, format, bytes) in [
            ("notes.txt.gz", "gzip", gzip(payload)),
            ("notes.txt.bz2", "bzip2", bzip2(payload)),
            ("notes.txt.xz", "xz", xz(payload)),
            ("notes.txt.zst", "zstd", zstd(payload)),
        ] {
            let archive = dir.path().join(file_name);
            std::fs::write(&archive, bytes).unwrap();

            let listing = list(&archive, None).unwrap();
            assert_eq!(listing.format, format, "{file_name}");
            assert_eq!(listing.entries.len(), 1, "{file_name}");
            assert_eq!(listing.entries[0].path.as_str(), "notes.txt", "{file_name}");
            assert_eq!(listing.encoding, "utf-8", "{file_name}");

            let mut reader = open_reader(&archive, None).unwrap();
            assert_eq!(
                reader
                    .read_entry_bytes(&ArcPath::parse("notes.txt").unwrap())
                    .unwrap(),
                payload,
                "{file_name}"
            );
        }
    }

    #[test]
    fn lists_7z_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("bundle.7z");
        write_7z(&archive);

        let listing = list(&archive, None).unwrap();

        assert_eq!(listing.format, "7z");
        assert_eq!(listing.encoding, "utf-8");
        assert_eq!(
            listing
                .entries
                .iter()
                .map(|entry| entry.path.as_str())
                .collect::<Vec<_>>(),
            ["readme.txt", "nested/中文.txt"]
        );
        assert_eq!(listing.entries[1].size, Some(5));

        let mut reader = open_reader(&archive, None).unwrap();
        assert_eq!(
            reader
                .read_entry_bytes(&ArcPath::parse("nested/中文.txt").unwrap())
                .unwrap(),
            b"world"
        );
    }

    // RAR4 与 RAR5 由 `unrar-rs` 引擎同时支持，但仓库夹具由 WinRAR 7.30
    // 生成、只有 RAR5（该版本不接受 `-ma4`）；RAR4 的魔数分派由
    // `Rar4 | Rar5` 共用分支保证，旧式文件名解码另有引擎级单元测试，
    // 这里只保留 RAR5 端到端覆盖。
    #[test]
    fn lists_rar_archive() {
        let archive = rar_fixture("sample.rar");

        let listing = list(&archive, None).unwrap();

        assert_eq!(listing.format, "rar");
        assert_eq!(listing.encoding, "utf-8");
        assert_eq!(listing.entries.len(), 4);
        assert_eq!(
            listing.entries.iter().filter(|entry| !entry.is_dir).count(),
            3
        );
        assert!(listing
            .entries
            .iter()
            .any(|entry| entry.path.as_str() == "中文名.txt"));

        let mut reader = open_reader(&archive, None).unwrap();
        assert_eq!(
            reader
                .read_entry_bytes(&ArcPath::parse("hello.txt").unwrap())
                .unwrap(),
            b"hello rar"
        );
    }

    #[test]
    fn detects_iso_and_reports_unsupported() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("image.iso");
        // ISO 9660 的主卷描述符签名位于偏移 0x8001；文件长度覆盖签名末端。
        let mut bytes = vec![0u8; 0x8006];
        bytes[0x8001..0x8006].copy_from_slice(b"CD001");
        std::fs::write(&archive, bytes).unwrap();

        assert_eq!(detect_format(&archive).unwrap(), Format::Iso);

        let error = list(&archive, None).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unsupported);
        assert!(
            error.detail.contains("Iso"),
            "unexpected detail: {}",
            error.detail
        );
    }

    #[test]
    fn truncated_gzip_reports_corrupt() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("cut.txt.gz");
        let mut bytes = gzip(&b"hello gzip, truncated before the end".repeat(16));
        bytes.truncate(bytes.len() * 2 / 3);
        std::fs::write(&archive, bytes).unwrap();

        let error = list(&archive, None).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Corrupt);
    }

    /// 仓库根目录下的编码覆盖夹具（重建见 `testdata/encoding/README.md`）。
    fn encoding_fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../testdata/encoding")
            .join(name)
    }

    #[test]
    fn list_with_encoding_decodes_names_and_reports_the_override() {
        let archive = encoding_fixture("gbk-flagged.zip");

        let listing =
            list_with_encoding(&archive, None, EncodingHint::Fixed(Encoding::Gbk)).unwrap();

        // 覆盖时 `encoding` 报告覆盖值，便于 UI 回显。
        assert_eq!(listing.encoding, "gbk");
        assert_eq!(listing.entries[1].path.as_str(), "会议记录.docx");
    }

    #[test]
    fn list_without_the_override_keeps_the_existing_behaviour() {
        let archive = encoding_fixture("gbk-flagged.zip");

        let listing = list(&archive, None).unwrap();

        // EFS 标志误置的夹具按现状报 UTF-8，中文名保持乱码。
        assert_eq!(listing.encoding, "utf-8");
        assert_ne!(listing.entries[1].path.as_str(), "会议记录.docx");
    }

    #[test]
    fn open_reader_with_encoding_reaches_the_reader() {
        let archive = encoding_fixture("gbk-flagged.zip");

        let mut reader =
            open_reader_with_encoding(&archive, None, EncodingHint::Fixed(Encoding::Gbk)).unwrap();
        let names: Vec<_> = reader
            .entries()
            .unwrap()
            .iter()
            .map(|entry| entry.path.as_str().to_owned())
            .collect();

        assert_eq!(names[1], "会议记录.docx");
    }

    #[test]
    fn parses_encoding_slugs() {
        assert_eq!(parse_encoding_slug(None).unwrap(), EncodingHint::Auto);
        assert_eq!(
            parse_encoding_slug(Some("auto")).unwrap(),
            EncodingHint::Auto
        );
        assert_eq!(
            parse_encoding_slug(Some("utf-8")).unwrap(),
            EncodingHint::Fixed(Encoding::Utf8)
        );
        assert_eq!(
            parse_encoding_slug(Some("gbk")).unwrap(),
            EncodingHint::Fixed(Encoding::Gbk)
        );
        assert_eq!(
            parse_encoding_slug(Some("big5")).unwrap(),
            EncodingHint::Fixed(Encoding::Big5)
        );
        assert_eq!(
            parse_encoding_slug(Some("shift-jis")).unwrap(),
            EncodingHint::Fixed(Encoding::ShiftJis)
        );
        assert_eq!(
            parse_encoding_slug(Some("cp437")).unwrap(),
            EncodingHint::Fixed(Encoding::Cp437)
        );

        let error = parse_encoding_slug(Some("utf8")).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unsupported);
    }
}
