//! 真实顺序流读取器与解压管线的集成测试。

use std::fs;
use std::io::Write;
use std::path::Path;

use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::limits::Limits;
use zex_core::progress::{CancelToken, NoopProgress};
use zex_core::ArchiveReader;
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

fn options(dest: &Path) -> ExtractOptions {
    ExtractOptions {
        dest: dest.to_path_buf(),
        conflict: ConflictPolicy::Overwrite,
        limits: Limits::default(),
        preserve_mtime: false,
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
