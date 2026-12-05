use zex_core::path::ArcPath;
use zex_core::reader::ArchiveReader;
use zex_formats::write::{create_writer, CompressionLevel, OutputFormat};
use zex_formats::zip_fmt::ZipReader;

#[test]
fn zip_roundtrip_preserves_names_and_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("sample.zip");

    let mut writer = create_writer(&out, OutputFormat::Zip, CompressionLevel::Normal).unwrap();
    writer.add_dir("folder/", None).unwrap();
    writer
        .add_file("folder/hello.txt", None, 5, &mut &b"hello"[..])
        .unwrap();
    writer
        .add_file("中文.txt", None, 6, &mut "你好".as_bytes())
        .unwrap();
    writer.finish().unwrap();

    let mut reader = ZipReader::open(&out).unwrap();
    let entries = reader.entries().unwrap();
    assert!(entries
        .iter()
        .any(|e| e.path.as_str() == "folder/hello.txt"));
    assert!(entries.iter().any(|e| e.path.as_str() == "中文.txt"));

    let mut buf = Vec::new();
    reader
        .read_entry(&ArcPath::parse("folder/hello.txt").unwrap(), &mut buf)
        .unwrap();
    assert_eq!(buf, b"hello");
}

#[test]
fn tar_gz_roundtrip_preserves_names_and_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("sample.tar.gz");

    let mut writer = create_writer(&out, OutputFormat::TarGz, CompressionLevel::Fast).unwrap();
    writer.add_dir("folder/", None).unwrap();
    writer
        .add_file("folder/hello.txt", None, 5, &mut &b"hello"[..])
        .unwrap();
    writer.finish().unwrap();

    let mut reader = zex_formats::compressed_fmt::CompressedReader::open(&out).unwrap();
    let entries = reader.entries().unwrap();
    assert!(entries
        .iter()
        .any(|e| e.path.as_str() == "folder/hello.txt"));
    let mut buf = Vec::new();
    reader
        .read_entry(&ArcPath::parse("folder/hello.txt").unwrap(), &mut buf)
        .unwrap();
    assert_eq!(buf, b"hello");
}

#[test]
fn tar_gz_rejects_declared_size_mismatch() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("sample.tar.gz");
    let mut writer = create_writer(&out, OutputFormat::TarGz, CompressionLevel::Fast).unwrap();

    let err = writer
        .add_file("a.txt", None, 6, &mut &b"short"[..])
        .unwrap_err();
    assert_eq!(err.kind, zex_core::ErrorKind::Io);
}

#[test]
fn sevenz_roundtrip_preserves_names_and_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("sample.7z");

    let mut writer = create_writer(&out, OutputFormat::SevenZ, CompressionLevel::Normal).unwrap();
    writer.add_dir("folder/", None).unwrap();
    writer
        .add_file("folder/hello.txt", None, 5, &mut &b"hello"[..])
        .unwrap();
    writer.finish().unwrap();

    let mut reader = zex_formats::sevenz_fmt::SevenZReader::open(&out).unwrap();
    let entries = reader.entries().unwrap();
    assert!(entries
        .iter()
        .any(|e| e.path.as_str() == "folder/hello.txt"));
    let mut buf = Vec::new();
    reader
        .read_entry(&ArcPath::parse("folder/hello.txt").unwrap(), &mut buf)
        .unwrap();
    assert_eq!(buf, b"hello");
}
