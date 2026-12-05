use std::io::Write;

use zex_app::create_job::{run_create, CreateError, CreateRequest};
use zex_app::list_archive;
use zex_core::progress::CancelToken;
use zex_formats::write::{CompressionLevel, OutputFormat};

fn request(
    sources: Vec<std::path::PathBuf>,
    archive: std::path::PathBuf,
    append: bool,
) -> CreateRequest {
    CreateRequest {
        sources,
        output: archive.clone(),
        format: OutputFormat::Zip,
        level: CompressionLevel::Normal,
        append_to: append.then_some(archive),
        encoding: None,
        overwrite: true,
    }
}

#[test]
fn append_keeps_old_entries_and_adds_new() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.txt");
    std::fs::write(&old, b"old").unwrap();
    let archive = dir.path().join("a.zip");
    run_create(
        &request(vec![old], archive.clone(), false),
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap();

    let new_file = dir.path().join("new.txt");
    std::fs::write(&new_file, b"new").unwrap();
    run_create(
        &request(vec![new_file], archive.clone(), true),
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap();

    let listing = list_archive(&archive, None, None).unwrap();
    let names: Vec<_> = listing.entries.iter().map(|e| e.path.as_str()).collect();
    assert!(names.contains(&"old.txt"));
    assert!(names.contains(&"new.txt"));
}

#[test]
fn append_works_for_tar_family_and_7z() {
    for (format, extension) in [
        (OutputFormat::TarGz, "tar.gz"),
        (OutputFormat::Tar, "tar"),
        (OutputFormat::SevenZ, "7z"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old.txt");
        std::fs::write(&old, b"old").unwrap();
        let archive = dir.path().join(format!("a.{extension}"));
        let mut first = request(vec![old], archive.clone(), false);
        first.format = format;
        run_create(&first, &mut |_| {}, &CancelToken::new()).unwrap();

        let new_file = dir.path().join("new.txt");
        std::fs::write(&new_file, b"new").unwrap();
        let mut second = request(vec![new_file], archive.clone(), true);
        second.format = format;
        run_create(&second, &mut |_| {}, &CancelToken::new()).unwrap();

        let listing = list_archive(&archive, None, None).unwrap();
        let names: Vec<_> = listing.entries.iter().map(|e| e.path.as_str()).collect();
        assert!(names.contains(&"old.txt"));
        assert!(names.contains(&"new.txt"));
    }
}

#[test]
fn append_to_encrypted_zip_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("secret.zip");
    let file = std::fs::File::create(&archive).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .with_aes_encryption(zip::AesMode::Aes256, "password");
    zip.start_file("a.txt", options).unwrap();
    zip.write_all(b"a").unwrap();
    zip.finish().unwrap();

    let new_file = dir.path().join("new.txt");
    std::fs::write(&new_file, b"new").unwrap();
    let err = run_create(
        &request(vec![new_file], archive.clone(), true),
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap_err();
    assert!(matches!(err, CreateError::EncryptedAppend));
}

#[test]
fn cancel_append_preserves_original_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.txt");
    std::fs::write(&old, b"old").unwrap();
    let archive = dir.path().join("a.zip");
    run_create(
        &request(vec![old], archive.clone(), false),
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap();
    let before = std::fs::read(&archive).unwrap();

    let new_file = dir.path().join("new.txt");
    std::fs::write(&new_file, b"new").unwrap();
    let cancel = CancelToken::new();
    let result = run_create(
        &request(vec![new_file], archive.clone(), true),
        &mut |_| cancel.cancel(),
        &cancel,
    );
    assert!(matches!(result, Err(CreateError::Cancelled)));
    assert_eq!(std::fs::read(&archive).unwrap(), before);
}

#[test]
fn new_file_replaces_old_directory_subtree() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("A");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("b.txt"), b"b").unwrap();
    let archive = dir.path().join("a.zip");
    run_create(
        &request(vec![folder], archive.clone(), false),
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap();

    let other = dir.path().join("other");
    std::fs::create_dir(&other).unwrap();
    let file_a = other.join("A");
    std::fs::write(&file_a, b"now a file").unwrap();
    run_create(
        &request(vec![file_a], archive.clone(), true),
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap();

    let listing = list_archive(&archive, None, None).unwrap();
    let names: Vec<_> = listing.entries.iter().map(|e| e.path.as_str()).collect();
    assert!(names.contains(&"A"));
    assert!(!names.iter().any(|name| name.starts_with("A/")));
}
