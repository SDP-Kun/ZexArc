# 压缩写入 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 给 ZexArch 增加新建 ZIP / TAR.GZ / 7z 与向当前归档追加文件的能力。

**Architecture:** `zex-formats` 新增统一的 `ArchiveWriter` 抽象与三种格式实现；`zex-app` 负责源路径规划、遍历、进度、取消、临时文件与原子替换；追加走「解压旧归档到临时目录 → 重建 → 原子替换」。UI 通过 `jobs.rs` 的后台命令/事件驱动对话框与进度面板。

**Tech Stack:** Rust 2021、egui/eframe 0.38、`zip` 2、`tar` 0.4、`flate2` 1、`sevenz-rust2` 0.27（`compress` 特性）、`rfd` 0.18、`windows-sys` 0.61。

**Spec:** `docs/superpowers/specs/2026-12-05-compression-design.md`

## Global Constraints

- 只写 ZIP、TAR.GZ、7z；RAR 只能读，禁止创建。
- 压缩级别固定三档：`Fast=1`、`Normal=6`、`Max=9`。
- 不实现加密写入；遇到加密归档拒绝追加。
- 归档内部路径统一用 `/`，写前必须经 `zex_core::path::ArcPath` 校验。
- 源文件名必须是合法 UTF-8；否则整体失败并报 `InvalidName`。
- 新建时符号链接 / junction / 其他重解析点跳过，不中断任务，计入 `skipped_symlinks`。
- 追加只保证普通文件与目录；链接、特殊条目、ZIP 注释/extra field/PAX xattr 不保留，对话框需显示该限制。
- 空目录必须保留。
- 同名条目：新建时报错；追加时新源优先，按第 5.2.1 节的前缀规则处理文件/目录冲突。
- 追加沿用当前列表的编码提示读取旧归档，写出的条目统一为 UTF-8；完成后清空编码覆盖并重列。
- 追加的旧归档解压限额按 listing 推导（至少为默认值），不用固定 16 GiB 上限。
- `mtime` 写入必须携带 `MtimeKind`：ZIP 的 `WallClock` 原样写回，源文件的 `Unix` 转本地墙钟；TAR.GZ / 7z 用 Unix 时间。
- 写入先落 `<output>.zexpart`，成功后原子替换；取消或失败必须删除临时文件，原文件不变。
- Windows 原子替换用 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)`。
- 单文件复制用 1 MiB 缓冲循环，不允许整文件读入内存。
- 同一时间只允许一个后台任务（解压或压缩）。
- 新 UI 文案必须同时提供中文与英文。
- 输出路径若位于某个源目录内，必须从条目规划中排除，避免把自己压进去。

## Review Focus

1. 输出归档位于源目录内部（例如压缩 `D:\work` 到 `D:\work\out.zip`）：必须排除输出文件与 `.zexpart`，否则会递归/自包含。Task 5 测试覆盖。
2. Windows 大小写不敏感重名（`A.txt` 与 `a.txt`）：新建时必须按小写归一化后判重，否则解压时互相覆盖。Task 4 测试覆盖。
3. 规划后源文件被删除或无法打开：必须整体失败、清理临时文件、不破坏已有输出。Task 5 测试覆盖。
4. 压缩或追加中途取消：原归档字节不变，`.zexpart` 与临时目录不残留。Task 5 / Task 6 测试覆盖。
5. 非 UTF-8 文件名（Windows 非法代理项）：必须报 `InvalidName` 且不产生半成品。Task 4 测试覆盖（`cfg(windows)`）。

---

## Task 1: 写入抽象与 ZIP writer

**Files:**
- Create: `crates/zex-formats/src/write/mod.rs`
- Create: `crates/zex-formats/src/write/zip_write.rs`
- Modify: `crates/zex-formats/src/lib.rs`（新增 `pub mod write;`）
- Test: `crates/zex-formats/tests/write_roundtrip.rs`

**Interfaces:**
- Consumes: `zex_core::{ArchiveError, ErrorKind}`、`zex_core::path::ArcPath`、`zip` crate。
- Produces:
  ```rust
  pub enum OutputFormat { Zip, TarGz, SevenZ }
  pub enum CompressionLevel { Fast, Normal, Max }
  pub trait ArchiveWriter {
      fn add_dir(&mut self, path: &str, mtime: Option<(i64, MtimeKind)>) -> Result<(), ArchiveError>;
      fn add_file(&mut self, path: &str, mtime: Option<(i64, MtimeKind)>, size: u64,
                  data: &mut dyn std::io::Read) -> Result<(), ArchiveError>;
      fn finish(self: Box<Self>) -> Result<(), ArchiveError>;
  }
  pub fn create_writer(output: &Path, format: OutputFormat, level: CompressionLevel)
      -> Result<Box<dyn ArchiveWriter>, ArchiveError>;
  ```

- [ ] **Step 1: 写会失败的 roundtrip 测试**

```rust
// crates/zex-formats/tests/write_roundtrip.rs
use std::io::Read;
use zex_core::limits::Limits;
use zex_core::path::ArcPath;
use zex_core::reader::ArchiveReader;
use zex_formats::write::{
    create_writer, CompressionLevel, OutputFormat,
};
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
        .add_file("中文.txt", None, 6, &mut &b"你好"[..])
        .unwrap();
    writer.finish().unwrap();

    let mut reader = ZipReader::open(&out).unwrap();
    let entries = reader.entries().unwrap();
    assert!(entries.iter().any(|e| e.path.as_str() == "folder/hello.txt"));
    assert!(entries.iter().any(|e| e.path.as_str() == "中文.txt"));

    let mut buf = Vec::new();
    reader
        .read_entry(&ArcPath::parse("folder/hello.txt").unwrap(), &mut buf)
        .unwrap();
    assert_eq!(buf, b"hello");
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-formats --test write_roundtrip`
Expected: FAIL，`unresolved import zex_formats::write`。

- [ ] **Step 3: 实现 trait、`create_writer` 与 ZIP writer**

`mod.rs`：定义枚举、trait、`create_writer`；`TarGz` / `SevenZ` 暂时返回 `ErrorKind::Unsupported` 的 `ArchiveError`。

`zip_write.rs`：`ZipWriter<File>` 包装为 `ZipSink`；`add_dir` 调 `add_directory`；`add_file` 用 `start_file` + `std::io::copy`；`finish` 调 `ZipWriter::finish`。`SimpleFileOptions` 固定 `compression_method(Deflated)`，`compression_level(Some(level))`（Fast=1/Normal=6/Max=9）。mtime 写入规则：`MtimeKind::WallClock` 直接把 Unix 秒当 UTC 拆出年月日时分秒写 `zip::DateTime`；`MtimeKind::Unix` 先用 `time::UtcOffset::current_local_offset()` 转本地墙钟（`zex-formats` 的 `time` 依赖开启 `local-offset` 特性），失败则回退 UTC。无效时间回退默认时间。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-formats --test write_roundtrip`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add crates/zex-formats/src/write crates/zex-formats/src/lib.rs crates/zex-formats/tests/write_roundtrip.rs
git commit -m "feat(formats): add zip writer and archive writer abstraction"
```

---

## Task 2: TAR.GZ writer

**Files:**
- Create: `crates/zex-formats/src/write/tar_gz_write.rs`
- Modify: `crates/zex-formats/src/write/mod.rs`
- Test: `crates/zex-formats/tests/write_roundtrip.rs`

**Interfaces:**
- Consumes: Task 1 的 `ArchiveWriter` / `CompressionLevel`；`flate2`、`tar`。
- Produces: `create_writer(..., OutputFormat::TarGz, ...)` 可用的实现。

- [ ] **Step 1: 加失败测试**

```rust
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
    assert!(entries.iter().any(|e| e.path.as_str() == "folder/hello.txt"));
    let mut buf = Vec::new();
    reader
        .read_entry(&ArcPath::parse("folder/hello.txt").unwrap(), &mut buf)
        .unwrap();
    assert_eq!(buf, b"hello");
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-formats --test write_roundtrip tar_gz_roundtrip -- --exact`
Expected: FAIL，`Unsupported`。

- [ ] **Step 3: 实现 `TarGzSink`**

`GzEncoder<File>` + `tar::Builder`；目录写 `Header::new_gnu()`，`set_entry_type(EntryType::Directory)`，`set_mode(0o755)`，`set_size(0)`；文件 `set_size(size)`、`set_mode(0o644)`、`set_mtime(mtime.unwrap_or(now))`，`append_data(&mut header, path, data)`；`finish` 依次结束 builder 与 encoder。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-formats --test write_roundtrip`
Expected: PASS（两个测试）。

- [ ] **Step 5: 提交**

```bash
git add crates/zex-formats/src/write crates/zex-formats/tests/write_roundtrip.rs
git commit -m "feat(formats): add tar.gz writer"
```

---

## Task 3: 7z writer 与生产特性

**Files:**
- Modify: `crates/zex-formats/Cargo.toml`（生产依赖 `sevenz-rust2` 增加 `compress`）
- Create: `crates/zex-formats/src/write/sevenz_write.rs`
- Modify: `crates/zex-formats/src/write/mod.rs`
- Test: `crates/zex-formats/tests/write_roundtrip.rs`

**Interfaces:**
- Consumes: `sevenz_rust2::{ArchiveWriter, ArchiveEntry, EncoderConfiguration, Lzma2Options}`。
- Produces: `create_writer(..., OutputFormat::SevenZ, ...)` 可用。

- [ ] **Step 1: 加失败测试**

```rust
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
    assert!(entries.iter().any(|e| e.path.as_str() == "folder/hello.txt"));
    let mut buf = Vec::new();
    reader
        .read_entry(&ArcPath::parse("folder/hello.txt").unwrap(), &mut buf)
        .unwrap();
    assert_eq!(buf, b"hello");
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-formats --test write_roundtrip sevenz_roundtrip -- --exact`
Expected: FAIL，`Unsupported`。

- [ ] **Step 3: 加生产特性并实现 `SevenZSink`**

`Cargo.toml` 生产依赖改为：

```toml
sevenz-rust2 = { version = "0.27.0", default-features = false, features = ["aes256", "bzip2", "ppmd", "deflate", "compress"] }
```

实现：`ArchiveWriter::create(output)`；`set_content_methods(vec![Lzma2Options::from_level(level).into()])`；文件用 `ArchiveEntry::new_file(path)` + `push_archive_entry(entry, Some(data))`，目录用 `new_directory` + `None`。`finish` 调 `finish()`。mtime 转换不顺时留默认值并写注释。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-formats --test write_roundtrip`
Expected: PASS（三个测试）。

- [ ] **Step 5: 提交**

```bash
git add crates/zex-formats/Cargo.toml crates/zex-formats/src/write crates/zex-formats/tests/write_roundtrip.rs
git commit -m "feat(formats): add 7z writer"
```

---

## Task 4: `zex-app` 源规划

**Files:**
- Create: `crates/zex-app/src/create_job.rs`
- Modify: `crates/zex-app/src/lib.rs`（`pub mod create_job;` 与导出）
- Test: `crates/zex-app/tests/create_plan.rs`

**Interfaces:**
- Consumes: `zex_core::path::ArcPath`、`std::fs`。
- Produces:
  ```rust
  #[derive(Debug, Clone)]
  pub struct SourceRoot { pub path: PathBuf, pub include_root: bool }

  #[derive(Debug, Clone)]
  pub struct EntryPlan {
      pub archive_path: String,
      pub source: Option<PathBuf>, // None 表示目录条目
      pub size: u64,
      pub mtime: Option<i64>,
      pub mtime_kind: zex_core::MtimeKind,
      pub is_dir: bool,
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum CreateError {
      NoSources, SourceMissing(PathBuf), DuplicateEntry(String),
      InvalidName(PathBuf), UnsupportedFormat(String), EncryptedAppend,
      OutputExists, LimitExceeded(String), Io(String), Cancelled,
  }

  pub fn source_roots(paths: &[PathBuf]) -> Vec<SourceRoot>;
  pub fn plan_entries(
      roots: &[SourceRoot],
      exclude: &[PathBuf],
  ) -> Result<Vec<EntryPlan>, CreateError>;
  ```

- [ ] **Step 1: 写失败的规划测试**

```rust
use std::fs;
use zex_app::create_job::{plan_entries, source_roots, CreateError};

#[test]
fn single_folder_includes_itself_as_root() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("photos");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.jpg"), b"x").unwrap();

    let roots = source_roots(&[folder.clone()]);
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
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("A.txt");
    let b = dir.path().join("a.txt");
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

    let plans = plan_entries(&source_roots(&[folder]), &[out.clone()]).unwrap();
    assert!(!plans.iter().any(|p| p.source.as_deref() == Some(out.as_path())));
    assert!(!plans.iter().any(|p| p.archive_path.ends_with(".zexpart")));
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
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app --test create_plan`
Expected: FAIL，模块不存在。

- [ ] **Step 3: 实现规划**

- `source_roots`：恰好一个目录 → `include_root = true`；其余（单文件/多文件/混合）→ 每个 `include_root = false`。
- 遍历用 `fs::symlink_metadata`；重解析点跳过（不进入计划）。
- 目录条目以 `/` 结尾；文件路径用 `path.to_str()`，失败返回 `InvalidName`。
- 用 `ArcPath::parse` 校验相对路径；`path.strip_prefix(root)` 只用于 `include_root=true` 的根。
- 归档路径判重用 `to_lowercase()`（Windows 语义）。
- 排除 `exclude` 中的绝对路径以及任何以 `.zexpart` 结尾的文件。
- 大小取 `metadata.len()`；mtime 取 `modified()` 转 Unix 秒；`mtime_kind` 固定 `MtimeKind::Unix`；失败为 `None`。追加时旧条目的 `mtime_kind` 取自 listing。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app --test create_plan`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add crates/zex-app/src/create_job.rs crates/zex-app/src/lib.rs crates/zex-app/tests/create_plan.rs
git commit -m "feat(app): plan archive entries for compression"
```

---

## Task 5: 新建压缩包管线

**Files:**
- Modify: `crates/zex-app/src/create_job.rs`
- Modify: `crates/zex-app/Cargo.toml`（Windows 依赖）
- Test: `crates/zex-app/tests/create_job.rs`

**Interfaces:**
- Consumes: Task 1-3 的 `create_writer`、Task 4 的 `plan_entries` / `source_roots`。
- Produces:
  ```rust
  #[derive(Debug, Clone)]
  pub struct CreateRequest {
      pub sources: Vec<PathBuf>,
      pub output: PathBuf,
      pub format: zex_formats::write::OutputFormat,
      pub level: zex_formats::write::CompressionLevel,
      pub append_to: Option<PathBuf>,
      pub encoding: Option<String>,
      pub overwrite: bool,
  }
  #[derive(Debug, Clone)]
  pub struct CreateProgress { pub processed: u64, pub total: u64, pub current: String }
  #[derive(Debug, Clone)]
  pub struct CreateReport { pub output: PathBuf, pub entries: usize, pub bytes: u64, pub skipped_symlinks: usize }

  pub fn run_create(
      request: &CreateRequest,
      progress: &mut dyn FnMut(CreateProgress),
      cancel: &zex_core::progress::CancelToken,
  ) -> Result<CreateReport, CreateError>;
  ```

- [ ] **Step 1: 写失败的新建测试**

```rust
use zex_app::create_job::{run_create, CreateError, CreateRequest};
use zex_core::progress::CancelToken;
use zex_formats::write::{CompressionLevel, OutputFormat};

fn write_tree(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("a.txt"), b"alpha").unwrap();
    std::fs::write(root.join("sub/b.txt"), b"beta").unwrap();
}

#[test]
fn creates_zip_with_progress() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    write_tree(&src);
    let out = dir.path().join("out.zip");
    let req = CreateRequest {
        sources: vec![src],
        output: out.clone(),
        format: OutputFormat::Zip,
        level: CompressionLevel::Normal,
        append_to: None,
        encoding: None,
        overwrite: false,
    };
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

    let req = CreateRequest { sources: vec![src], output: out.clone(), format: OutputFormat::Zip, level: CompressionLevel::Normal, append_to: None, encoding: None, overwrite: true };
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
    let req = CreateRequest { sources: vec![src], output: out.clone(), format: OutputFormat::Zip, level: CompressionLevel::Normal, append_to: None, encoding: None, overwrite: true };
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
        sources: vec![a, b.clone()], output: out.clone(), format: OutputFormat::Zip,
        level: CompressionLevel::Normal, append_to: None,
        encoding: None, overwrite: true,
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
    assert!(matches!(result, Err(CreateError::SourceMissing(_)) | Err(CreateError::Io(_))));
    assert_eq!(std::fs::read(&out).unwrap(), b"original");
    assert!(!dir.path().join("out.zip.zexpart").exists());
}

#[test]
fn existing_output_requires_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    write_tree(&src);
    let out = dir.path().join("out.zip");
    std::fs::write(&out, b"old").unwrap();
    let req = CreateRequest {
        sources: vec![src], output: out.clone(), format: OutputFormat::Zip,
        level: CompressionLevel::Normal, append_to: None,
        encoding: None, overwrite: false,
    };
    let err = run_create(&req, &mut |_| {}, &CancelToken::new()).unwrap_err();
    assert!(matches!(err, CreateError::OutputExists));
    assert_eq!(std::fs::read(&out).unwrap(), b"old");
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app --test create_job`
Expected: FAIL，`run_create` 不存在。

- [ ] **Step 3: 实现管线**

- 校验源非空、输出扩展名与格式匹配（`.zip` / `.tar.gz` / `.7z`）；非追加模式下若输出已存在且 `!request.overwrite`，返回 `OutputExists`。
- `plan_entries(&source_roots(&request.sources), &[output.clone()])`。
- 临时文件 `output.with_extension(format!("{}.zexpart", ext))`，放在同目录。
- 进度节流：`Instant` 每 100ms 或累计 1 MiB 回调；总字节从计划求和。
- 每个文件 `File::open` 后用 64 KiB 缓冲复制（总缓冲可 1 MiB），循环内 `cancel.check()`。
- 成功：`writer.finish()`，`atomic_replace(temp, output)`。
- 失败/取消：删除临时文件，返回错误。
- `atomic_replace`：Windows 用 `MoveFileExW`；`crates/zex-app/Cargo.toml` 增加：
  ```toml
  [target.'cfg(windows)'.dependencies]
  windows-sys = { version = "0.61", features = ["Win32_Storage_FileSystem"] }
  ```

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app --test create_job`
Expected: PASS（5 个测试）。

- [ ] **Step 5: 提交**

```bash
git add crates/zex-app/src/create_job.rs crates/zex-app/Cargo.toml crates/zex-app/tests/create_job.rs
git commit -m "feat(app): create archives with progress and atomic replace"
```

---

## Task 6: 追加到当前归档

**Files:**
- Modify: `crates/zex-app/src/create_job.rs`
- Test: `crates/zex-app/tests/create_append.rs`

**Interfaces:**
- Consumes: Task 5 的 `run_create`；`zex_app::list_archive`、`run_extract`、`ConflictPolicy`。
- Produces: `CreateRequest.append_to = Some(path)` 时可用。

- [ ] **Step 1: 写失败的追加测试**

```rust
use zex_app::create_job::{run_create, CreateError, CreateRequest};
use zex_app::list_archive;
use zex_core::progress::CancelToken;
use zex_formats::write::{CompressionLevel, OutputFormat};

#[test]
fn append_keeps_old_entries_and_adds_new() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.txt");
    std::fs::write(&old, b"old").unwrap();
    let archive = dir.path().join("a.zip");
    // 先新建一个包含 old.txt 的 ZIP
    let first = CreateRequest { sources: vec![old], output: archive.clone(), format: OutputFormat::Zip, level: CompressionLevel::Fast, append_to: None, encoding: None, overwrite: false };
    run_create(&first, &mut |_| {}, &CancelToken::new()).unwrap();

    let new_file = dir.path().join("new.txt");
    std::fs::write(&new_file, b"new").unwrap();
    let second = CreateRequest { sources: vec![new_file], output: archive.clone(), format: OutputFormat::Zip, level: CompressionLevel::Normal, append_to: Some(archive.clone()), encoding: None, overwrite: true };
    run_create(&second, &mut |_| {}, &CancelToken::new()).unwrap();

    let listing = list_archive(&archive, None, None).unwrap();
    let names: Vec<_> = listing.entries.iter().map(|e| e.path.as_str()).collect();
    assert!(names.contains(&"old.txt"));
    assert!(names.contains(&"new.txt"));
}

#[test]
fn cancel_append_preserves_original_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.txt");
    std::fs::write(&old, b"old").unwrap();
    let archive = dir.path().join("a.zip");
    let first = CreateRequest { sources: vec![old], output: archive.clone(), format: OutputFormat::Zip, level: CompressionLevel::Fast, append_to: None, encoding: None, overwrite: false };
    run_create(&first, &mut |_| {}, &CancelToken::new()).unwrap();
    let before = std::fs::read(&archive).unwrap();

    let new_file = dir.path().join("new.txt");
    std::fs::write(&new_file, b"new").unwrap();
    let cancel = CancelToken::new();
    let second = CreateRequest { sources: vec![new_file], output: archive.clone(), format: OutputFormat::Zip, level: CompressionLevel::Normal, append_to: Some(archive.clone()), encoding: None, overwrite: true };
    let result = run_create(&second, &mut |_| cancel.cancel(), &cancel);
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
    let first = CreateRequest { sources: vec![folder], output: archive.clone(), format: OutputFormat::Zip, level: CompressionLevel::Fast, append_to: None, encoding: None, overwrite: false };
    run_create(&first, &mut |_| {}, &CancelToken::new()).unwrap();

    let other = dir.path().join("other");
    std::fs::create_dir(&other).unwrap();
    let file_a = other.join("A");
    std::fs::write(&file_a, b"now a file").unwrap();
    let second = CreateRequest { sources: vec![file_a], output: archive.clone(), format: OutputFormat::Zip, level: CompressionLevel::Normal, append_to: Some(archive.clone()), encoding: None, overwrite: true };
    run_create(&second, &mut |_| {}, &CancelToken::new()).unwrap();

    let listing = list_archive(&archive, None, None).unwrap();
    let names: Vec<_> = listing.entries.iter().map(|e| e.path.as_str()).collect();
    assert!(names.contains(&"A"));
    assert!(!names.iter().any(|n| n.starts_with("A/")));
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app --test create_append`
Expected: FAIL，当前 `append_to` 被忽略或报错。

- [ ] **Step 3: 实现追加**

- 打开归档：`list_archive(&archive, None, request.encoding.as_deref())`。
- 拒绝 `format == "rar"`、`gzip` / `bzip2` / `xz` / `zstd`（单文件流）、任何 `entry.encrypted`；错误分别为 `UnsupportedFormat` / `EncryptedAppend`。
- 临时目录：`std::env::temp_dir().join("ZexArch/create/<pid>-<nanos>")`，用 Drop 守卫删除。
- 用 `zex_core::extract` 直接解压（`open_reader_with_encoding` 改为 `pub(crate)` 可用），`ExtractOptions.limits` 按 listing 推导：`max_entries = old.len() + new_plan.len() + 1024`，`max_total_bytes = old_size + new_size + 1 GiB`，`max_ratio` 保持默认；`conflict = Overwrite`、`preserve_mtime = false`、`password = None`、`encoding = 当前 hint`。
- 冲突算法：先收集新计划的全部路径（小写）。旧条目 `p` 被丢弃当且仅当：新计划存在同路径；或新计划有文件路径 `p` 的祖先（即旧 `p` 在新文件 `A` 的 `A/...` 下）；或旧 `p` 是新目录路径的精确文件冲突。`A/` 对 `A/...` 是合并，不整体丢弃。
- 新计划 = 旧目录 root（`include_root=false`）+ 新 sources；实现上用一次遍历同时产出旧、新条目并按上述规则过滤。
- 用 `output = request.append_to`、`format` 按扩展名推断（`.zip` / `.tar.gz` / `.7z`），级别用请求的级别。
- 调用 Task 5 的写入流程（`overwrite = true`，因为目标就是原归档）；成功后临时目录由守卫删除。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app --test create_append`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add crates/zex-app/src/create_job.rs crates/zex-app/tests/create_append.rs
git commit -m "feat(app): append files to the current archive"
```

---

## Task 7: 后台命令、对话框与入口

**Files:**
- Modify: `apps/desktop-egui/src/jobs.rs`
- Create: `apps/desktop-egui/src/ui/compress_dialog.rs`
- Modify: `apps/desktop-egui/src/ui/mod.rs`
- Modify: `apps/desktop-egui/src/ui/header.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Modify: `apps/desktop-egui/src/i18n.rs`
- Test: `apps/desktop-egui/src/ui/compress_dialog.rs`（单元测试）

**Interfaces:**
- Consumes: Task 5 / 6 的 `CreateRequest`、`run_create`、`CreateProgress`、`CreateReport`。
- Produces:
  - `jobs::Command::Create(CreateRequest)`
  - `jobs::Event::CreateProgress(CreateProgress)` / `CreateDone(CreateReport)` / `CreateFailed { message: String }`
  - `ui::compress_dialog::{CompressState, CompressOutcome, show_compress_dialog, default_output_name}`
  - `HeaderAction::Compress`（新建）与 `HeaderAction::AddToArchive`（追加到当前归档；格式不支持时禁用）

- [ ] **Step 1: 写默认输出名的单元测试**

```rust
#[test]
fn default_output_name_for_single_folder_uses_folder_name() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("photos");
    std::fs::create_dir(&folder).unwrap();
    let out = default_output_name(&[folder.clone()], OutputFormat::Zip).unwrap();
    assert_eq!(out.file_name().unwrap(), "photos.zip");
}

#[test]
fn default_output_name_for_multiple_sources_uses_archive_zip() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    std::fs::write(&a, b"a").unwrap();
    std::fs::write(&b, b"b").unwrap();
    let out = default_output_name(&[a, b], OutputFormat::Zip).unwrap();
    assert_eq!(out.file_name().unwrap(), "archive.zip");
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-arch-egui compress_dialog`
Expected: FAIL，模块不存在。

- [ ] **Step 3: 实现 jobs、对话框与接线**

- `jobs.rs`：新增 `Command::Create`，在 `run` 线程 spawn `run_create`，进度事件排队、`ctx.request_repaint()`；完成/失败事件。
- `compress_dialog.rs`：按设计文档 5.3.2 画源列表、输出、格式、级别、追加提示、底部按钮；返回 `CompressOutcome::{None, Cancel, Start(CreateRequest)}`。
- `header.rs`：在「解压到…」后加「压缩」「添加」两个按钮；「添加」在打开的归档为 ZIP / TAR.GZ / 7z 时可用，RAR / 单文件流显示禁用态与提示。
- `app.rs`：
  - `View::Archive` 下保留 `compress: Option<CompressState>`；「压缩」打开新建模式，「添加」打开追加模式（`append_to` = 当前归档，`encoding` = 当前编码提示）。
  - 拖放规则按设计文档 5.3.1；已有归档 + 普通文件 → 追加模式。
  - 解压/压缩互斥；进度状态复用 `ExtractUiState` 风格的 `CreateUiState`。
  - 输出已存在时先弹确认；确认后把 `overwrite = true` 写进 `CreateRequest`。
  - 追加完成：用 `encoding=None` 重列当前归档并保留仍存在的 `current_dir`；新建完成：完成面板提供「打开压缩包」「打开所在文件夹」。
- `i18n.rs`：加入设计文档 5.3.4 的键，中英齐全。
- `ui/mod.rs`：`pub mod compress_dialog;`。

- [ ] **Step 4: 跑测试与编译**

Run: `cargo test -p zex-arch-egui`；`cargo clippy -p zex-arch-egui --all-targets -- -D warnings`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add apps/desktop-egui/src
git commit -m "feat(ui): add compression dialog, drag entry and progress"
```

---

## Task 8: 全量验证与打包

**Files:**
- Modify: 只在修复验证发现的问题时改代码。

- [ ] **Step 1: 全量格式与测试**

Run: `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
Expected: 全部 PASS。

- [ ] **Step 2: 手工矩阵**

用包含中文名、空目录、1 MiB 以上文件的测试目录：

1. 新建 ZIP、TAR.GZ、7z，逐个在应用中打开，核对条目与内容。
2. 对每种格式追加一个文件，核对旧条目保留、新条目出现；追加后列表自动刷新。
3. 用 GBK 覆盖打开一个 ZIP 后追加，确认完成后编码提示回到自动、旧中文名不乱码。
4. 压缩或追加中取消，确认原文件未变、无 `.zexpart`、无临时目录。
5. 把输出路径设在源目录内，确认输出文件没有被打进包。
6. 拖入普通文件、文件夹、混合内容各一次。
7. 打开 RAR / 单文件 `.gz`，确认「添加」按钮为禁用态。

- [ ] **Step 3: Release 与绿色版**

```powershell
Get-Process ZexArch -ErrorAction SilentlyContinue | Stop-Process -Force
cargo build --release -p zex-arch-egui
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-green.ps1
```

Expected: `target/green/ZexArch-0.1.0-win-x64.zip` 生成；启动绿色版可完成上述手工步骤。

- [ ] **Step 4: 提交修复与打包脚本改动**

```bash
git add -A
git commit -m "chore: verify compression end to end"
```
