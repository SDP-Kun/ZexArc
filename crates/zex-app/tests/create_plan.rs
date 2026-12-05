use std::fs;

use zex_app::create_job::{plan_entries, source_roots, CreateError};

#[test]
fn single_folder_includes_itself_as_root() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("photos");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.jpg"), b"x").unwrap();

    let roots = source_roots(std::slice::from_ref(&folder));
    let plans = plan_entries(&roots, &[]).unwrap();
    let names: Vec<_> = plans.iter().map(|p| p.archive_path.as_str()).collect();
    assert!(names.contains(&"photos/"));
    assert!(names.contains(&"photos/a.jpg"));
}

#[test]
fn multiple_files_live_at_archive_root() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fs::write(&a, b"a").unwrap();
    fs::write(&b, b"b").unwrap();

    let plans = plan_entries(&source_roots(&[a, b]), &[]).unwrap();
    let names: Vec<_> = plans.iter().map(|p| p.archive_path.as_str()).collect();
    assert!(names.contains(&"a.txt"));
    assert!(names.contains(&"b.txt"));
}

#[test]
fn duplicate_names_are_rejected_case_insensitively() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let a = first.path().join("A.txt");
    let b = second.path().join("a.txt");
    fs::write(&a, b"a").unwrap();
    fs::write(&b, b"b").unwrap();

    let err = plan_entries(&source_roots(&[a, b]), &[]).unwrap_err();
    assert!(matches!(err, CreateError::DuplicateEntry(_)));
}

#[test]
fn output_inside_source_is_excluded() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("work");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("keep.txt"), b"k").unwrap();
    let out = folder.join("out.zip");
    fs::write(&out, b"zip").unwrap();

    let plans = plan_entries(
        &source_roots(std::slice::from_ref(&folder)),
        std::slice::from_ref(&out),
    )
    .unwrap();
    assert!(!plans
        .iter()
        .any(|p| p.source.as_deref() == Some(out.as_path())));
    assert!(!plans.iter().any(|p| p.archive_path.ends_with(".zexpart")));
}

#[test]
fn empty_directory_is_included() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("empty");
    fs::create_dir(&folder).unwrap();

    let plans = plan_entries(&source_roots(&[folder]), &[]).unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].archive_path, "empty/");
    assert!(plans[0].is_dir);
}

#[test]
fn regular_zexpart_file_is_not_silently_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("work");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("notes.zexpart"), b"data").unwrap();

    let plans = plan_entries(&source_roots(std::slice::from_ref(&folder)), &[]).unwrap();
    assert!(plans
        .iter()
        .any(|plan| plan.archive_path == "work/notes.zexpart"));
}

#[cfg(windows)]
#[test]
fn invalid_utf16_name_is_rejected() {
    use std::os::windows::ffi::OsStringExt;

    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join(std::ffi::OsString::from_wide(&[0xD800]));
    fs::write(&bad, b"x").unwrap();
    let err = plan_entries(&source_roots(&[bad]), &[]).unwrap_err();
    assert!(matches!(err, CreateError::InvalidName(_)));
}
