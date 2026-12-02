use std::io::Write;

use zex_core::encoding::Encoding;
use zex_core::{ArcPath, ArchiveReader, ErrorKind};
use zex_formats::zip_fmt::ZipReader;

mod support;
use support::{make_truncated_zip, make_zip};

fn write_temp(bytes: &[u8]) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(bytes).unwrap();
    f.as_file().sync_all().unwrap();
    f
}

#[test]
fn lists_entries_in_order() {
    let bytes = make_zip(&[(b"a.txt", b"aaa"), (b"dir/b.bin", &[0u8; 10])]);
    let f = write_temp(&bytes);
    let mut r = ZipReader::open(f.path()).unwrap();
    let entries = r.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path.as_str(), "a.txt");
    assert_eq!(entries[0].size, 3);
    assert_eq!(entries[1].path.as_str(), "dir/b.bin");
}

#[test]
fn reads_entry_bytes() {
    let bytes = make_zip(&[(b"a.txt", b"hello")]);
    let f = write_temp(&bytes);
    let mut r = ZipReader::open(f.path()).unwrap();
    let data = r
        .read_entry_bytes(&ArcPath::parse("a.txt").unwrap())
        .unwrap();
    assert_eq!(data, b"hello");
}

#[test]
fn gbk_names_are_decoded() {
    let gbk = encoding_rs::GBK.encode("会议记录.docx").0.into_owned();
    let bytes = make_zip(&[(&gbk, b"x")]);
    let f = write_temp(&bytes);
    let mut r = ZipReader::open(f.path()).unwrap();
    assert_eq!(r.detected_encoding(), Encoding::Gbk);
    assert_eq!(r.entries().unwrap()[0].path.as_str(), "会议记录.docx");
}

#[test]
fn traversal_entry_is_rejected() {
    let bytes = make_zip(&[(b"../evil.txt", b"x")]);
    let f = write_temp(&bytes);
    let mut r = ZipReader::open(f.path()).unwrap();
    let err = r.entries().unwrap_err();
    assert_eq!(err.kind, ErrorKind::UnsafePath);
}

#[test]
fn truncated_zip_reports_corrupt() {
    let f = write_temp(&make_truncated_zip());
    assert!(matches!(ZipReader::open(f.path()), Err(e) if e.kind == ErrorKind::Corrupt));
}
