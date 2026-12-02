use std::collections::HashMap;

use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::progress::{CancelToken, NoopProgress, ProgressSink};
use zex_core::{ArcPath, ArchiveError, ArchiveReader, Entry, ErrorKind};

struct FakeReader {
    files: HashMap<String, Vec<u8>>,
    fail_on: Option<String>,
}

impl FakeReader {
    fn new(files: impl IntoIterator<Item = (&'static str, Vec<u8>)>) -> Self {
        Self {
            files: files.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            fail_on: None,
        }
    }

    fn failing_on(mut self, path: &str) -> Self {
        self.fail_on = Some(path.to_string());
        self
    }
}

impl ArchiveReader for FakeReader {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> {
        unimplemented!()
    }

    fn read_entry(
        &mut self,
        path: &ArcPath,
        out: &mut dyn std::io::Write,
    ) -> Result<(), ArchiveError> {
        if self.fail_on.as_deref() == Some(path.as_str()) {
            return Err(ArchiveError::new(ErrorKind::Corrupt, "fixture"));
        }
        out.write_all(self.files.get(path.as_str()).unwrap())
            .unwrap();
        Ok(())
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        Ok(self.files.get(path.as_str()).unwrap().clone())
    }
}

struct CancelAfterFirstBytes(CancelToken);

impl ProgressSink for CancelAfterFirstBytes {
    fn on_entry(&self, _path: &str) {}
    fn on_bytes(&self, _n: u64) {
        self.0.cancel();
    }
    fn on_done(&self) {}
}

fn entry(path: &str, size: u64) -> Entry {
    Entry {
        path: ArcPath::parse(path).unwrap(),
        size,
        compressed: Some(size / 2),
        mtime: None,
        is_dir: false,
        encrypted: false,
    }
}

fn opts(dest: &std::path::Path, conflict: ConflictPolicy) -> ExtractOptions {
    ExtractOptions {
        dest: dest.to_path_buf(),
        conflict,
        limits: Default::default(),
        preserve_mtime: false,
    }
}

#[test]
fn writes_files_under_destination() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = FakeReader::new([("a.txt", b"aaa".to_vec()), ("dir/b.txt", b"bb".to_vec())]);
    let entries = vec![entry("a.txt", 3), entry("dir/b.txt", 2)];
    let report = extract(
        &mut reader,
        &entries,
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(report.written, 2);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "aaa"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("dir/b.txt")).unwrap(),
        "bb"
    );
}

#[test]
fn skip_leaves_existing_file_untouched() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new".to_vec())]);
    let report = extract(
        &mut reader,
        &[entry("a.txt", 3)],
        &opts(dir.path(), ConflictPolicy::Skip),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(report.skipped, 1);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "old"
    );
}

#[test]
fn overwrite_replaces_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new".to_vec())]);
    extract(
        &mut reader,
        &[entry("a.txt", 3)],
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "new"
    );
}

#[test]
fn rename_creates_suffix_when_conflict() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new".to_vec())]);
    let report = extract(
        &mut reader,
        &[entry("a.txt", 3)],
        &opts(dir.path(), ConflictPolicy::Rename),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(
        report.renamed,
        vec![("a.txt".to_string(), "a (1).txt".to_string())]
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a (1).txt")).unwrap(),
        "new"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "old"
    );
}

#[test]
fn cancel_midway_leaves_no_partial_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = FakeReader::new([("a.txt", b"aaa".to_vec()), ("b.txt", b"bbb".to_vec())]);
    let entries = vec![entry("a.txt", 3), entry("b.txt", 3)];
    let token = CancelToken::new();
    let sink = CancelAfterFirstBytes(token.clone());
    let err = extract(
        &mut reader,
        &entries,
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &sink,
        &token,
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn corrupted_source_cleans_up_partial_output() {
    let dir = tempfile::tempdir().unwrap();
    let reader = FakeReader::new([("a.txt", b"aaa".to_vec()), ("b.txt", b"bbb".to_vec())])
        .failing_on("b.txt");
    let mut reader = reader;
    let entries = vec![entry("a.txt", 3), entry("b.txt", 3)];
    let err = extract(
        &mut reader,
        &entries,
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Corrupt);
    assert!(!dir.path().join("a.txt").exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn failed_overwrite_preserves_original_and_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "original").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new".to_vec())]).failing_on("a.txt");
    let err = extract(
        &mut reader,
        &[entry("a.txt", 3)],
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Corrupt);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "original"
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn cancel_removes_directories_created_by_this_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = FakeReader::new([("nested/a.txt", b"aaa".to_vec())]);
    let entries = vec![
        Entry {
            path: ArcPath::parse("nested").unwrap(),
            size: 0,
            compressed: None,
            mtime: None,
            is_dir: true,
            encrypted: false,
        },
        entry("nested/a.txt", 3),
    ];
    let token = CancelToken::new();
    let sink = CancelAfterFirstBytes(token.clone());
    let err = extract(
        &mut reader,
        &entries,
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &sink,
        &token,
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
