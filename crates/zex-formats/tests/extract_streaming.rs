//! 真实顺序流读取器与解压管线的集成测试。

use std::fs;
use std::io::Write;
use std::path::Path;

use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::limits::Limits;
use zex_core::progress::{CancelToken, NoopProgress, ProgressSink};
use zex_core::{ArchiveReader, ErrorKind};
use zex_formats::compressed_fmt::CompressedReader;

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn make_tar(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for &(name, data) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, name, data).unwrap();
    }
    builder.into_inner().unwrap()
}

fn write_archive(dir: &Path, entries: &[(&str, &[u8])]) -> std::path::PathBuf {
    let path = dir.join("bundle.tar.gz");
    fs::write(&path, gzip(&make_tar(entries))).unwrap();
    path
}

/// 第一次收到字节进度时请求取消，模拟用户中途取消。
struct CancelAfterFirstBytes(CancelToken);

impl ProgressSink for CancelAfterFirstBytes {
    fn on_entry(&self, _path: &str) {}
    fn on_bytes(&self, _n: u64) {
        self.0.cancel();
    }
    fn on_done(&self) {}
}

fn options(dest: &Path) -> ExtractOptions {
    ExtractOptions {
        dest: dest.to_path_buf(),
        conflict: ConflictPolicy::Overwrite,
        password: None,
        limits: Limits::default(),
        preserve_mtime: false,
        encoding: zex_core::encoding::EncodingHint::Auto,
    }
}

#[test]
fn extracts_tar_gz_through_streaming_pipeline() {
    let dir = tempfile::tempdir().unwrap();
    let archive = write_archive(
        dir.path(),
        &[
            ("a.txt", b"aaa"),
            ("nested/b.txt", b"bbb"),
            ("c.txt", b"ccc"),
        ],
    );
    let dest = dir.path().join("out");

    let mut reader = CompressedReader::open(&archive).unwrap();
    let entries = reader.entries().unwrap();
    let report = extract(
        &mut reader,
        &entries,
        &options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 3);
    assert_eq!(report.bytes, 9);
    assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "aaa");
    assert_eq!(
        fs::read_to_string(dest.join("nested/b.txt")).unwrap(),
        "bbb"
    );
    assert_eq!(fs::read_to_string(dest.join("c.txt")).unwrap(), "ccc");
}

#[test]
fn selective_streaming_extract_writes_only_requested_entries() {
    let dir = tempfile::tempdir().unwrap();
    let archive = write_archive(
        dir.path(),
        &[
            ("a.txt", b"aaa"),
            ("nested/b.txt", b"bbb"),
            ("c.txt", b"ccc"),
        ],
    );
    let dest = dir.path().join("out");

    let mut reader = CompressedReader::open(&archive).unwrap();
    let entries: Vec<_> = reader
        .entries()
        .unwrap()
        .into_iter()
        .filter(|entry| entry.path.as_str() == "nested/b.txt")
        .collect();
    let report = extract(
        &mut reader,
        &entries,
        &options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 1);
    assert_eq!(report.bytes, 3);
    assert_eq!(
        fs::read_to_string(dest.join("nested/b.txt")).unwrap(),
        "bbb"
    );
    assert!(!dest.join("a.txt").exists());
    assert!(!dest.join("c.txt").exists());
}

#[test]
fn duplicate_archive_paths_keep_first_entry() {
    let dir = tempfile::tempdir().unwrap();
    // 同名条目的第二个内容可能是恶意载荷；旧实现按路径解析到首个条目，
    // 流式路径必须同样保持首个出现，而不是让后者覆盖前者。
    let archive = write_archive(dir.path(), &[("a.txt", b"good"), ("a.txt", b"evil")]);
    let dest = dir.path().join("out");

    let mut reader = CompressedReader::open(&archive).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    let report = extract(
        &mut reader,
        &entries,
        &options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 1);
    assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "good");
}

#[test]
fn reversed_selection_uses_caller_order() {
    let dir = tempfile::tempdir().unwrap();
    let archive = write_archive(dir.path(), &[("a.txt", b"aaa"), ("b.txt", b"bbb")]);
    let dest = dir.path().join("out");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("a.txt"), "old-a").unwrap();
    fs::write(dest.join("b.txt"), "old-b").unwrap();

    let mut reader = CompressedReader::open(&archive).unwrap();
    let mut entries = reader.entries().unwrap();
    entries.reverse();

    let mut opts = options(&dest);
    opts.conflict = ConflictPolicy::Rename;
    let report = extract(
        &mut reader,
        &entries,
        &opts,
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    // 调用方顺序 [b, a] 必须决定改名记录顺序，即使归档顺序是 [a, b]。
    assert_eq!(
        report.renamed,
        vec![
            ("b.txt".to_string(), "b (1).txt".to_string()),
            ("a.txt".to_string(), "a (1).txt".to_string()),
        ]
    );
    assert_eq!(fs::read_to_string(dest.join("b (1).txt")).unwrap(), "bbb");
    assert_eq!(fs::read_to_string(dest.join("a (1).txt")).unwrap(), "aaa");
    assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "old-a");
    assert_eq!(fs::read_to_string(dest.join("b.txt")).unwrap(), "old-b");
}

#[test]
fn streaming_extract_enforces_actual_byte_budget() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("bomb.txt.gz");
    // 单文件压缩流不记录解压大小；只有按实际写出的字节数核对才能拦住。
    fs::write(&archive, gzip(&vec![b'x'; 1024 * 1024])).unwrap();
    let dest = dir.path().join("out");

    let mut reader = CompressedReader::open(&archive).unwrap();
    let entries = reader.entries().unwrap();
    let mut opts = options(&dest);
    opts.limits = Limits {
        max_total_bytes: 4096,
        ..Limits::default()
    };
    let error = extract(
        &mut reader,
        &entries,
        &opts,
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();

    assert_eq!(error.kind, ErrorKind::LimitExceeded);
    assert_eq!(error.entry.as_deref(), Some("bomb.txt"));
    assert!(!dest.exists(), "partial output must be rolled back");
}

#[test]
fn streaming_extract_cancel_cleans_partial_output() {
    let dir = tempfile::tempdir().unwrap();
    let archive = write_archive(dir.path(), &[("a.txt", b"aaaa"), ("b.txt", b"bbbb")]);
    let dest = dir.path().join("out");

    let mut reader = CompressedReader::open(&archive).unwrap();
    let entries = reader.entries().unwrap();
    let token = CancelToken::new();
    let progress = CancelAfterFirstBytes(token.clone());
    let error = extract(&mut reader, &entries, &options(&dest), &progress, &token).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert!(!dest.exists(), "partial output must be rolled back");
}

#[test]
fn streaming_extract_reports_missing_entry() {
    let dir = tempfile::tempdir().unwrap();
    let archive = write_archive(dir.path(), &[("a.txt", b"aaa")]);
    let dest = dir.path().join("out");

    let mut reader = CompressedReader::open(&archive).unwrap();
    let mut entries = reader.entries().unwrap();
    entries[0].path = zex_core::ArcPath::parse("missing.txt").unwrap();
    let error = extract(
        &mut reader,
        &entries,
        &options(&dest),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();

    assert_eq!(error.kind, zex_core::ErrorKind::Corrupt);
    assert_eq!(error.entry.as_deref(), Some("missing.txt"));
    assert!(
        !dest.exists(),
        "rollback must remove directories created by this run"
    );
}
