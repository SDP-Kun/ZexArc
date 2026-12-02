use std::io::Write;
use std::path::{Path, PathBuf};

use zex_core::encoding::Encoding;
use zex_core::limits::Limits;
use zex_core::progress::CancelToken;
use zex_core::{ArcPath, ArchiveReader, Entry, EntrySink, ErrorKind, MtimeKind};
use zex_formats::rar_fmt::RarReader;

/// 记录流式解压收到的条目与内容。
#[derive(Default)]
struct RecordingSink {
    entries: Vec<(String, Vec<u8>)>,
    current: String,
    data: Vec<u8>,
}

impl EntrySink for RecordingSink {
    fn begin_entry(&mut self, entry: &Entry) -> Result<(), zex_core::ArchiveError> {
        self.current = entry.path.as_str().to_owned();
        self.data.clear();
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<(), zex_core::ArchiveError> {
        self.data.extend_from_slice(data);
        Ok(())
    }

    fn end_entry(&mut self) -> Result<(), zex_core::ArchiveError> {
        self.entries.push((
            std::mem::take(&mut self.current),
            std::mem::take(&mut self.data),
        ));
        Ok(())
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/rar")
        .join(name)
}

fn write_temp(bytes: &[u8]) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(bytes).unwrap();
    f.as_file().sync_all().unwrap();
    f
}

#[test]
fn lists_rar_entries_with_chinese_name() {
    let mut reader = RarReader::open(&fixture("sample.rar")).unwrap();
    assert_eq!(reader.detected_encoding(), Encoding::Utf8);

    let entries = reader.entries().unwrap();
    // 归档里还有一个 WinRAR 写入的显式 `nested` 目录条目。
    assert_eq!(entries.len(), 4);
    assert_eq!(entries.iter().filter(|entry| !entry.is_dir).count(), 3);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.path.as_str())
            .collect::<Vec<_>>(),
        ["hello.txt", "nested/b.txt", "中文名.txt", "nested"]
    );

    let hello = entries
        .iter()
        .find(|entry| entry.path.as_str() == "hello.txt")
        .expect("hello.txt");
    assert_eq!(hello.size, Some(9));
    assert!(!hello.is_dir);
    assert!(!hello.encrypted);
    assert!(hello.mtime.is_some());
    assert_eq!(hello.mtime_kind, MtimeKind::Unix);

    // RAR 头里的 `nested\b.txt`（RAR5 也可能是 `nested/b.txt`）统一归一化为 `/`。
    let nested = entries
        .iter()
        .find(|entry| entry.path.as_str() == "nested/b.txt")
        .expect("nested/b.txt");
    assert_eq!(nested.size, Some(6));

    let chinese = entries
        .iter()
        .find(|entry| entry.path.as_str() == "中文名.txt")
        .expect("中文名.txt");
    assert_eq!(chinese.size, Some(8));
    assert_eq!(chinese.mtime_kind, MtimeKind::Unix);

    let directory = entries
        .iter()
        .find(|entry| entry.path.as_str() == "nested")
        .expect("nested directory");
    assert!(directory.is_dir);
    assert_eq!(directory.size, Some(0));
}

#[test]
fn reads_rar_entry_bytes() {
    let mut reader = RarReader::open(&fixture("sample.rar")).unwrap();
    assert_eq!(reader.entries().unwrap().len(), 4);

    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("hello.txt").unwrap())
            .unwrap(),
        b"hello rar"
    );
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("nested/b.txt").unwrap())
            .unwrap(),
        b"nested"
    );
    // 中文文件名与内容都按原始字节往返；内容不是 UTF-8，验证读取路径不做转码。
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("中文名.txt").unwrap())
            .unwrap(),
        b"\xD6\xD0\xCE\xC4\xC4\xDA\xC8\xDD"
    );
}

#[test]
fn streams_rar_entries_in_member_order() {
    let mut reader = RarReader::open(&fixture("sample.rar")).unwrap();
    reader.entries().unwrap();

    let mut sink = RecordingSink::default();
    reader
        .stream_entries(&mut sink, &CancelToken::new())
        .unwrap();

    assert_eq!(
        sink.entries,
        vec![
            ("hello.txt".to_string(), b"hello rar".to_vec()),
            ("nested/b.txt".to_string(), b"nested".to_vec()),
            (
                "中文名.txt".to_string(),
                b"\xD6\xD0\xCE\xC4\xC4\xDA\xC8\xDD".to_vec()
            ),
            ("nested".to_string(), Vec::new()),
        ]
    );
}

#[test]
fn reading_missing_entry_returns_error() {
    let mut reader = RarReader::open(&fixture("sample.rar")).unwrap();
    reader.entries().unwrap();

    let error = reader
        .read_entry_bytes(&ArcPath::parse("does-not-exist.txt").unwrap())
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Corrupt);
    assert_eq!(error.entry.as_deref(), Some("does-not-exist.txt"));
}

#[test]
fn reading_directory_entry_returns_zero_bytes() {
    let mut reader = RarReader::open(&fixture("sample.rar")).unwrap();
    reader.entries().unwrap();

    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("nested").unwrap())
            .unwrap(),
        Vec::<u8>::new()
    );
}

#[test]
fn encrypted_rar_entry_is_listed_but_read_requires_password() {
    let mut reader = RarReader::open(&fixture("sample_encrypted.rar")).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path.as_str(), "hello.txt");
    assert!(entries[0].encrypted);

    let error = reader
        .read_entry_bytes(&ArcPath::parse("hello.txt").unwrap())
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::PasswordRequired);
    assert_eq!(error.entry.as_deref(), Some("hello.txt"));
}

#[test]
fn listing_beyond_entry_cap_reports_limit_exceeded() {
    let limits = Limits {
        max_entries: 1,
        ..Limits::default()
    };
    match RarReader::open_with_limits(&fixture("sample.rar"), &limits) {
        Ok(_) => panic!("RAR listing exceeded the entry cap but still opened"),
        Err(error) => assert_eq!(error.kind, ErrorKind::LimitExceeded),
    }
}

#[test]
fn truncated_rar_reports_corrupt() {
    let full = std::fs::read(fixture("sample.rar")).unwrap();
    let cut = full.len() / 2;
    assert!(cut > 8, "archive too small to truncate meaningfully");
    let f = write_temp(&full[..cut]);

    assert!(matches!(
        RarReader::open(f.path()),
        Err(error) if error.kind == ErrorKind::Corrupt
    ));
}

#[test]
fn truncated_rar_data_reports_corrupt() {
    let full = std::fs::read(fixture("sample.rar")).unwrap();
    // 0xAB = 171：`中文名.txt` 的 header 已完整（数据从 0xA8 开始），
    // 但内容只剩 3 字节，足以验证「header 完好、成员数据截断」。
    let f = write_temp(&full[..0xAB]);

    let mut reader = RarReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[2].path.as_str(), "中文名.txt");

    let error = reader
        .read_entry_bytes(&ArcPath::parse("中文名.txt").unwrap())
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Corrupt);
    assert_eq!(error.entry.as_deref(), Some("中文名.txt"));
}
