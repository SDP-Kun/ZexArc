use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::limits::Limits;
use zex_core::progress::{CancelToken, NoopProgress, ProgressSink};
use zex_core::{ArcPath, ArchiveError, ArchiveReader, Entry, ErrorKind, MtimeKind};

struct FakeReader {
    files: HashMap<String, Vec<u8>>,
    fail_on: Option<String>,
}

impl FakeReader {
    fn new<S: Into<String>>(files: impl IntoIterator<Item = (S, Vec<u8>)>) -> Self {
        Self {
            files: files.into_iter().map(|(k, v)| (k.into(), v)).collect(),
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
        // 与真实 reader 一致：分块写并传播 writer 错误，而不是 panic。
        for chunk in self.files.get(path.as_str()).unwrap().chunks(64 * 1024) {
            out.write_all(chunk)
                .map_err(|error| ArchiveError::new(ErrorKind::Io, error.to_string()))?;
        }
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

/// 在第二个条目开始时取消：第一个覆盖已写入临时文件，但尚未提交。
struct CancelOnSecondEntry {
    token: CancelToken,
    seen: AtomicUsize,
}

impl ProgressSink for CancelOnSecondEntry {
    fn on_entry(&self, _path: &str) {
        if self.seen.fetch_add(1, Ordering::SeqCst) == 1 {
            self.token.cancel();
        }
    }
    fn on_bytes(&self, _n: u64) {}
    fn on_done(&self) {}
}

fn entry(path: &str, size: u64) -> Entry {
    Entry {
        path: ArcPath::parse(path).unwrap(),
        size: Some(size),
        compressed: Some(size / 2),
        mtime: None,
        mtime_kind: MtimeKind::Unix,
        is_dir: false,
        encrypted: false,
    }
}

/// 解压后大小未知、只有压缩大小的条目（单文件压缩流）。
fn unknown_size_entry(path: &str, compressed: u64) -> Entry {
    Entry {
        size: None,
        compressed: Some(compressed),
        ..entry(path, 0)
    }
}

fn opts(dest: &std::path::Path, conflict: ConflictPolicy) -> ExtractOptions {
    ExtractOptions {
        dest: dest.to_path_buf(),
        conflict,
        password: None,
        limits: Default::default(),
        preserve_mtime: false,
        encoding: zex_core::encoding::EncodingHint::Auto,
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
fn lying_declared_size_is_stopped_by_actual_byte_budget() {
    let dir = tempfile::tempdir().unwrap();
    // 头部声称只有 1 KiB，实际写出 1 MiB：只有按实际字节数核对才能拦住。
    let mut reader = FakeReader::new([("bomb.bin", vec![b'x'; 1024 * 1024])]);
    let mut options = opts(dir.path(), ConflictPolicy::Overwrite);
    options.limits = Limits {
        max_total_bytes: 4096,
        ..Limits::default()
    };

    let err = extract(
        &mut reader,
        &[entry("bomb.bin", 1024)],
        &options,
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();

    assert_eq!(err.kind, ErrorKind::LimitExceeded);
    assert_eq!(err.entry.as_deref(), Some("bomb.bin"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn unknown_size_with_forged_ratio_is_stopped_by_entry_cap() {
    let dir = tempfile::tempdir().unwrap();
    // 大小未知、压缩大小只有 1 字节，实际却解压出 1 KiB：声明值检查被跳过，
    // 必须由 `compressed * max_ratio` 的条目级上限在写入时拦住。
    let mut reader = FakeReader::new([("bomb.bin", vec![b'x'; 1024])]);
    let mut options = opts(dir.path(), ConflictPolicy::Overwrite);
    options.limits = Limits {
        max_ratio: 10.0,
        ..Limits::default()
    };

    let err = extract(
        &mut reader,
        &[unknown_size_entry("bomb.bin", 1)],
        &options,
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();

    assert_eq!(err.kind, ErrorKind::LimitExceeded);
    assert_eq!(err.entry.as_deref(), Some("bomb.bin"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn truthful_size_still_extracts_under_entry_cap() {
    let dir = tempfile::tempdir().unwrap();
    // 诚实条目：声明 1024 字节、压缩 512 字节，实际写出恰好 1024 字节。
    // 条目上限为 floor(512 * 200) = 102400，远大于实际值，不能误触发。
    let mut reader = FakeReader::new([("honest.bin", vec![b'y'; 1024])]);
    let report = extract(
        &mut reader,
        &[entry("honest.bin", 1024)],
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 1);
    assert_eq!(report.bytes, 1024);
    assert_eq!(
        std::fs::read(dir.path().join("honest.bin")).unwrap().len(),
        1024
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
fn cancel_after_one_overwrite_leaves_original_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old-a").unwrap();
    std::fs::write(dir.path().join("b.txt"), "old-b").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new-a".to_vec()), ("b.txt", b"new-b".to_vec())]);
    let token = CancelToken::new();
    let sink = CancelOnSecondEntry {
        token: token.clone(),
        seen: AtomicUsize::new(0),
    };

    let err = extract(
        &mut reader,
        &[entry("a.txt", 5), entry("b.txt", 5)],
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &sink,
        &token,
    )
    .unwrap_err();

    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "old-a"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "old-b"
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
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
fn later_failure_leaves_every_overwritten_original_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old-a").unwrap();
    std::fs::write(dir.path().join("b.txt"), "old-b").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new-a".to_vec()), ("b.txt", b"new-b".to_vec())])
        .failing_on("b.txt");

    let err = extract(
        &mut reader,
        &[entry("a.txt", 5), entry("b.txt", 5)],
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap_err();

    assert_eq!(err.kind, ErrorKind::Corrupt);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "old-a"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "old-b"
    );
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "temporary files must be removed: {names:?}");
}

#[test]
fn cancel_during_large_entry_returns_promptly() {
    let dir = tempfile::tempdir().unwrap();
    let size = 200 * 1024;
    let mut reader = FakeReader::new([("big.bin", vec![b'x'; size])]);
    let token = CancelToken::new();
    let sink = CancelAfterFirstBytes(token.clone());
    let err = extract(
        &mut reader,
        &[entry("big.bin", size as u64)],
        &opts(dir.path(), ConflictPolicy::Overwrite),
        &sink,
        &token,
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// 改名后的绝对路径超过 259 个 UTF-16 单元时必须带 `\\?\` 前缀才能创建。
#[cfg(windows)]
#[test]
fn long_path_rename_target_is_verbatim() {
    use std::os::windows::ffi::OsStrExt;

    fn wide_len(path: &std::path::Path) -> usize {
        path.as_os_str().encode_wide().count()
    }

    let dir = tempfile::tempdir().unwrap();
    let base_len = wide_len(dir.path()) + 1;
    let name_len = 259usize
        .checked_sub(base_len)
        .expect("temp directory path too long for this test");
    assert!(
        name_len > 8 && name_len <= 255,
        "unsupported file-name length: {name_len}"
    );
    let stem = "f".repeat(name_len - ".txt".len());
    let name = format!("{stem}.txt");
    let original = dir.path().join(&name);
    assert_eq!(wide_len(&original), 259);
    std::fs::write(&original, "old").unwrap();

    let mut reader = FakeReader::new([(name.as_str(), b"new".to_vec())]);
    let report = extract(
        &mut reader,
        &[entry(&name, 3)],
        &opts(dir.path(), ConflictPolicy::Rename),
        &NoopProgress,
        &CancelToken::new(),
    )
    .unwrap();

    assert_eq!(report.written, 1);
    let (recorded, renamed) = &report.renamed[0];
    assert_eq!(recorded, &name);
    assert_eq!(renamed, &format!("{stem} (1).txt"));

    // 改名后的 263 字符路径只有加 `\\?\` 才能读取，验证实现确实使用了前缀。
    let renamed_path = dir.path().join(renamed);
    let verbatim = format!(r"\\?\{}", renamed_path.display());
    assert_eq!(std::fs::read_to_string(verbatim).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(&original).unwrap(), "old");
}

#[test]
fn cancel_removes_directories_created_by_this_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = FakeReader::new([("nested/a.txt", b"aaa".to_vec())]);
    let entries = vec![
        Entry {
            path: ArcPath::parse("nested").unwrap(),
            size: Some(0),
            compressed: None,
            mtime: None,
            mtime_kind: MtimeKind::Unix,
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
