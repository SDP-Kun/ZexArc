use std::io::{Cursor, Write};

use sevenz_rust::nt_time::FileTime;
use sevenz_rust::{SevenZArchiveEntry, SevenZMethod, SevenZWriter};
use zex_core::encoding::Encoding;
use zex_core::{ArcPath, ArchiveReader, ErrorKind, MtimeKind};
use zex_formats::sevenz_fmt::SevenZReader;

fn write_temp(bytes: &[u8]) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(bytes).unwrap();
    f.as_file().sync_all().unwrap();
    f
}

fn file_entry(name: &str, data: &[u8]) -> SevenZArchiveEntry {
    let mut entry = SevenZArchiveEntry::new();
    entry.name = name.to_string();
    entry.has_stream = true;
    entry.size = data.len() as u64;
    entry
}

/// 用 `sevenz-rust` 的 writer 构造一个普通（非固体）7z 归档。
fn make_7z(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = SevenZWriter::new(Cursor::new(Vec::new())).unwrap();
    for (name, data) in entries {
        writer
            .push_archive_entry(file_entry(name, data), Some(Cursor::new(data.to_vec())))
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// 构造一个只加密内容、不加密头的 7z 归档，使条目元数据仍可读取。
fn make_encrypted_7z(name: &str, data: &[u8]) -> Vec<u8> {
    let mut writer = SevenZWriter::new(Cursor::new(Vec::new())).unwrap();
    writer.set_content_methods(vec![
        sevenz_rust::AesEncoderOptions::new("secret".into()).into(),
        SevenZMethod::LZMA2.into(),
    ]);
    writer.set_encrypt_header(false);
    writer
        .push_archive_entry(file_entry(name, data), Some(Cursor::new(data.to_vec())))
        .unwrap();
    writer.finish().unwrap().into_inner()
}

#[test]
fn lists_7z_entries_in_order() {
    let f = write_temp(&make_7z(&[("a.txt", b"aaa"), ("dir/b.bin", &[0u8; 10])]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    assert_eq!(reader.detected_encoding(), Encoding::Utf8);

    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path.as_str(), "a.txt");
    assert_eq!(entries[0].size, 3);
    assert!(!entries[0].is_dir);
    assert!(!entries[0].encrypted);
    assert_eq!(entries[1].path.as_str(), "dir/b.bin");
    assert_eq!(entries[1].size, 10);
}

#[test]
fn reads_7z_entry_bytes() {
    let f = write_temp(&make_7z(&[("a.txt", b"hello"), ("dir/b.bin", &[7u8; 32])]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    assert_eq!(reader.entries().unwrap().len(), 2);

    // 每次读取都重新打开归档；连续读取两个条目验证扫描后状态正确。
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("a.txt").unwrap())
            .unwrap(),
        b"hello"
    );
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("dir/b.bin").unwrap())
            .unwrap(),
        vec![7u8; 32]
    );
}

#[test]
fn truncated_7z_reports_corrupt() {
    let full = make_7z(&[("a.txt", b"hello world")]);
    let cut = full.len() / 2;
    assert!(cut > 40, "archive too small to truncate meaningfully");
    let f = write_temp(&full[..cut]);

    assert!(matches!(
        SevenZReader::open(f.path()),
        Err(error) if error.kind == ErrorKind::Corrupt
    ));
}

#[test]
fn encrypted_7z_entry_read_is_unsupported() {
    let f = write_temp(&make_encrypted_7z("secret.txt", b"top secret"));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path.as_str(), "secret.txt");
    assert!(entries[0].encrypted);

    let error = reader
        .read_entry_bytes(&ArcPath::parse("secret.txt").unwrap())
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert_eq!(error.entry.as_deref(), Some("secret.txt"));
}

#[test]
fn mtime_is_unix_seconds() {
    let mut entry = file_entry("stamped.txt", b"x");
    entry.has_last_modified_date = true;
    entry.last_modified_date = FileTime::from_unix_time(1_704_067_200).unwrap();

    let mut writer = SevenZWriter::new(Cursor::new(Vec::new())).unwrap();
    writer
        .push_archive_entry(entry, Some(Cursor::new(b"x".to_vec())))
        .unwrap();
    let f = write_temp(&writer.finish().unwrap().into_inner());

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries[0].mtime, Some(1_704_067_200));
    assert_eq!(entries[0].mtime_kind, MtimeKind::Unix);
}

#[test]
fn lists_directory_entry() {
    let mut directory = SevenZArchiveEntry::new();
    directory.name = "dir".to_string();
    directory.is_directory = true;

    let mut writer = SevenZWriter::new(Cursor::new(Vec::new())).unwrap();
    writer
        .push_archive_entry(directory, None::<Cursor<Vec<u8>>>)
        .unwrap();
    writer
        .push_archive_entry(
            file_entry("dir/a.txt", b"inside"),
            Some(Cursor::new(b"inside".to_vec())),
        )
        .unwrap();
    let f = write_temp(&writer.finish().unwrap().into_inner());

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let entries = reader.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].is_dir);
    assert_eq!(entries[0].path.as_str(), "dir");
    assert_eq!(entries[0].size, 0);
    assert!(!entries[1].is_dir);
    assert_eq!(
        reader
            .read_entry_bytes(&ArcPath::parse("dir/a.txt").unwrap())
            .unwrap(),
        b"inside"
    );
}

#[test]
fn traversal_entry_is_rejected() {
    let f = write_temp(&make_7z(&[("../evil.txt", b"x")]));

    let mut reader = SevenZReader::open(f.path()).unwrap();
    let error = reader.entries().unwrap_err();
    assert_eq!(error.kind, ErrorKind::UnsafePath);
}
