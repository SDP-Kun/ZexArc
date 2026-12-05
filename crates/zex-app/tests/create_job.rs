use zex_app::create_job::{run_create, CreateError, CreateRequest};
use zex_core::progress::CancelToken;
use zex_formats::write::{CompressionLevel, OutputFormat};

fn write_tree(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("a.txt"), b"alpha").unwrap();
    std::fs::write(root.join("sub/b.txt"), b"beta").unwrap();
}

fn zip_request(src: std::path::PathBuf, out: std::path::PathBuf) -> CreateRequest {
    CreateRequest {
        sources: vec![src],
        output: out,
        format: OutputFormat::Zip,
        level: CompressionLevel::Normal,
        append_to: None,
        encoding: None,
        overwrite: true,
    }
}

#[test]
fn creates_zip_with_progress() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    write_tree(&src);
    let out = dir.path().join("out.zip");
    let req = zip_request(src, out.clone());

    let mut last = None;
    run_create(&req, &mut |p| last = Some(p), &CancelToken::new()).unwrap();
    assert!(out.exists());
    assert!(last.unwrap().processed > 0);
}

#[test]
fn cancel_leaves_existing_output_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    write_tree(&src);
    let out = dir.path().join("out.zip");
    std::fs::write(&out, b"original").unwrap();

    let req = zip_request(src, out.clone());
    let cancel = CancelToken::new();
    let result = run_create(&req, &mut |_| cancel.cancel(), &cancel);
    assert!(matches!(result, Err(CreateError::Cancelled)));
    assert_eq!(std::fs::read(&out).unwrap(), b"original");
    assert!(!dir.path().join("out.zip.zexpart").exists());
}

#[test]
fn atomic_replace_overwrites_existing_output() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    write_tree(&src);
    let out = dir.path().join("out.zip");
    std::fs::write(&out, b"old").unwrap();
    let req = zip_request(src, out.clone());

    run_create(&req, &mut |_| {}, &CancelToken::new()).unwrap();
    assert_ne!(std::fs::read(&out).unwrap(), b"old");
}

#[test]
fn missing_source_after_planning_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    std::fs::write(&a, b"alpha").unwrap();
    std::fs::write(&b, b"beta").unwrap();
    let out = dir.path().join("out.zip");
    std::fs::write(&out, b"original").unwrap();

    let req = CreateRequest {
        sources: vec![a, b.clone()],
        output: out.clone(),
        format: OutputFormat::Zip,
        level: CompressionLevel::Normal,
        append_to: None,
        encoding: None,
        overwrite: true,
    };
    let result = run_create(
        &req,
        &mut |p| {
            if p.current.ends_with("a.txt") {
                let _ = std::fs::remove_file(&b);
            }
        },
        &CancelToken::new(),
    );
    assert!(matches!(
        result,
        Err(CreateError::SourceMissing(_)) | Err(CreateError::Io(_))
    ));
    assert_eq!(std::fs::read(&out).unwrap(), b"original");
    assert!(!dir.path().join("out.zip.zexpart").exists());
}

#[test]
fn compressing_source_onto_itself_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    write_tree(&src);
    let archive = dir.path().join("a.zip");
    run_create(
        &zip_request(src, archive.clone()),
        &mut |_| {},
        &CancelToken::new(),
    )
    .unwrap();
    let before = std::fs::read(&archive).unwrap();

    let mut req = zip_request(archive.clone(), archive.clone());
    req.overwrite = true;
    let err = run_create(&req, &mut |_| {}, &CancelToken::new()).unwrap_err();
    assert!(matches!(err, CreateError::OutputIsSource));
    assert_eq!(std::fs::read(&archive).unwrap(), before);
}

#[test]
fn existing_output_requires_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    write_tree(&src);
    let out = dir.path().join("out.zip");
    std::fs::write(&out, b"old").unwrap();
    let mut req = zip_request(src, out.clone());
    req.overwrite = false;

    let err = run_create(&req, &mut |_| {}, &CancelToken::new()).unwrap_err();
    assert!(matches!(err, CreateError::OutputExists));
    assert_eq!(std::fs::read(&out).unwrap(), b"old");
}
