# ZexArch P0 基础实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 从零搭出可运行的 ZexArch 桌面应用：能打开 ZIP / TAR，看到包内文件列表，解压到指定目录，并具备双主题、中英双语、路径安全与取消能力。

**Architecture:** Rust workspace 分两层——`zex-core` 放类型、错误、路径安全、编码探测与解压管线，`zex-formats` 放各格式读写实现；Tauri 壳只做命令转发与事件推送，前端（React + TS）只负责呈现与交互。核心库不依赖 Tauri，为后续 CLI、macOS/Linux 与 HarmonyOS 复用留路。

**Tech Stack:** Rust 1.92+ / edition 2021、Node 22+、Tauri 2、React 19 + TypeScript + Vite、`zip` 2、`tar` 0.4、`encoding_rs`、`i18next`、`@tanstack/react-virtual`、`zustand`、Vitest。

**Spec:** `docs/superpowers/specs/2026-12-02-zex-arc-design.md`

## Global Constraints

- 版本：Rust edition 2021，`rust-version = "1.92"`；Node.js 22+；npm 依赖使用 `package-lock.json` 锁定
- 许可：`MIT OR Apache-2.0`，仓库根放 `LICENSE-MIT` 与 `LICENSE-APACHE`
- 平台：仅 Windows 10 1809+ 为发布目标；核心库不得出现 `#[cfg(windows)]` 之外的条件编译分支阻塞其他平台编译
- 不拉起任何外部进程；允许静态链接 C/C++ 库
- 不要求管理员权限；注册表只写 `HKCU`
- Rust 侧禁止返回面向用户的自然语言；错误只返回 `ErrorKind` + `entry` + `detail`（detail 仅日志）
- 所有颜色/间距/圆角只允许来自 CSS 自定义属性（`--zx-*`），组件内禁止硬编码色值
- 界面文案一律走 i18n key，禁止硬编码中英文
- 不使用遥测、不联网
- 安装包目标 < 30 MB；冷启动到可交互 < 400 ms

## Review Focus

- **无 UTF-8 标志的中文文件名（GBK）**：必须显示为正确中文，解压落盘文件名也必须是中文，不能是乱码或替换字符。测试落在 Task 3 与 Task 4。
- **恶意路径条目**：`../x`、`/etc/x`、`C:\x`、`CON`、`NUL.txt` 必须被拒绝，且目标目录之外不能出现任何文件。测试落在 Task 1 与 Task 4。
- **截断或损坏的压缩包**：必须返回明确错误码，已写出的部分文件必须清理，原包不能被改动。测试落在 Task 4 与 Task 7。
- **十万级条目**：表格不得一次性渲染全部行，DOM 中同时存在的行数必须有上界。测试落在 Task 11。
- **中途取消**：取消后不留半成品文件，进度事件停止，界面回到可操作状态。测试落在 Task 7 与 Task 12。

---

## 文件结构

```
zex-arc/
├── Cargo.toml                     # workspace
├── rust-toolchain.toml
├── .gitignore
├── LICENSE-MIT
├── LICENSE-APACHE
├── crates/
│   ├── zex-core/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs            # 导出与 re-export
│   │       ├── error.rs          # ErrorKind / ArchiveError
│   │       ├── entry.rs          # Entry
│   │       ├── path.rs           # ArcPath（解析、规范化、安全检查）
│   │       ├── detect.rs         # 魔数探测
│   │       ├── encoding.rs       # 文件名编码打分与解码
│   │       ├── progress.rs       # ProgressSink / CancelToken
│   │       ├── limits.rs         # 解压限额
│   │       ├── extract.rs        # 解压管线、冲突策略、清理
│   │       └── reader.rs         # ArchiveReader trait
│   └── zex-formats/
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── zip_fmt.rs
│           └── tar_fmt.rs
├── apps/desktop/
│   ├── package.json
│   ├── vite.config.ts
│   ├── tsconfig.json
│   ├── index.html
│   ├── src/
│   │   ├── main.tsx
│   │   ├── App.tsx
│   │   ├── styles/tokens.css
│   │   ├── styles/global.css
│   │   ├── theme/ThemeProvider.tsx
│   │   ├── i18n/index.ts
│   │   ├── i18n/locales/zh-CN.json
│   │   ├── i18n/locales/en.json
│   │   ├── store/useArchiveStore.ts
│   │   ├── lib/commands.ts
│   │   ├── lib/format.ts
│   │   ├── components/Toolbar.tsx
│   │   ├── components/FileTable.tsx
│   │   ├── components/StatusBar.tsx
│   │   ├── components/EmptyState.tsx
│   │   └── components/ProgressDialog.tsx
│   └── src-tauri/
│       ├── Cargo.toml
│       ├── build.rs
│       ├── tauri.conf.json
│       ├── icons/                # 由图标脚本生成
│       └── src/
│           ├── main.rs
│           ├── lib.rs
│           ├── commands.rs
│           └── service.rs        # 可单测的业务层
├── tools/
│   └── icon-gen/                 # SVG → png/ico 生成器
└── .github/workflows/ci.yml
```

---

## Task 1: 工作区骨架与路径安全

**Files:**
- Create: `Cargo.toml`、`rust-toolchain.toml`、`.gitignore`、`LICENSE-MIT`、`LICENSE-APACHE`、`README.md`
- Create: `crates/zex-core/Cargo.toml`、`crates/zex-core/src/lib.rs`、`src/error.rs`、`src/entry.rs`、`src/path.rs`
- Test: `crates/zex-core/src/path.rs`（模块内 `#[cfg(test)]`）

**Interfaces:**
- Produces:
  - `zex_core::ArcPath::parse(raw: &str) -> Result<ArcPath, PathError>`
  - `ArcPath::as_str(&self) -> &str`、`ArcPath::to_native(&self, dest: &Path) -> PathBuf`
  - `zex_core::PathError { Traversal, Absolute, Reserved, Invalid }`（`#[derive(Debug, PartialEq, Eq)]`）
  - `zex_core::Entry { path: ArcPath, size: u64, compressed: Option<u64>, mtime: Option<i64>, is_dir: bool, encrypted: bool }`
  - `zex_core::ErrorKind`、`zex_core::ArchiveError`

- [ ] **Step 1: 建工作区与空 crate**

先初始化仓库：`git init -b main`。

根 `Cargo.toml`：

```toml
[workspace]
resolver = "2"
members = ["crates/zex-core"]   # Task 4 加 zex-formats，Task 8 加 Tauri 壳

[workspace.package]
version = "0.1.0"
edition = "2021"
rust-version = "1.92"
license = "MIT OR Apache-2.0"

[workspace.dependencies]
zex-core = { path = "crates/zex-core" }
zex-formats = { path = "crates/zex-formats" }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
encoding_rs = "0.8"
zip = { version = "2", default-features = false, features = ["deflate", "time"] }
tar = "0.4"
flate2 = "1"
time = "0.3"
tempfile = "3"
crc32fast = "1"
```

`crates/zex-core/Cargo.toml`：

```toml
[package]
name = "zex-core"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
serde.workspace = true
serde_json.workspace = true
encoding_rs.workspace = true
thiserror.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`crates/zex-core/src/lib.rs` 先只写模块声明与 re-export：

```rust
pub mod entry;
pub mod error;
pub mod path;

pub use entry::Entry;
pub use error::{ArchiveError, ErrorKind};
pub use path::{ArcPath, PathError};
```

`.gitignore`：`/target`、`node_modules/`、`apps/desktop/src-tauri/target`、`.superpowers/`、`*.log`。

`rust-toolchain.toml`：`channel = "stable"`、`components = ["rustfmt", "clippy"]`。

- [ ] **Step 2: 写失败的路径安全测试**

在 `crates/zex-core/src/path.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_relative_path() {
        assert_eq!(ArcPath::parse("docs/report.pdf").unwrap().as_str(), "docs/report.pdf");
    }

    #[test]
    fn normalizes_backslashes_and_dot_segments() {
        assert_eq!(ArcPath::parse("./a\\b\\c.txt").unwrap().as_str(), "a/b/c.txt");
    }

    #[test]
    fn rejects_parent_traversal() {
        assert_eq!(ArcPath::parse("../evil.txt"), Err(PathError::Traversal));
        assert_eq!(ArcPath::parse("a/../../evil.txt"), Err(PathError::Traversal));
        assert_eq!(ArcPath::parse("a/./../evil.txt"), Err(PathError::Traversal));
    }

    #[test]
    fn rejects_absolute_paths() {
        assert_eq!(ArcPath::parse("/etc/passwd"), Err(PathError::Absolute));
        assert_eq!(ArcPath::parse("C:/Windows/evil.dll"), Err(PathError::Absolute));
        assert_eq!(ArcPath::parse("\\\\server\\share\\x"), Err(PathError::Absolute));
    }

    #[test]
    fn rejects_windows_reserved_names() {
        assert_eq!(ArcPath::parse("CON"), Err(PathError::Reserved));
        assert_eq!(ArcPath::parse("a/NUL.txt"), Err(PathError::Reserved));
        assert_eq!(ArcPath::parse("LPT9"), Err(PathError::Reserved));
    }

    #[test]
    fn rejects_empty_and_nul() {
        assert_eq!(ArcPath::parse(""), Err(PathError::Invalid));
        assert_eq!(ArcPath::parse("a\0b"), Err(PathError::Invalid));
    }

    #[test]
    fn to_native_joins_under_destination() {
        let p = ArcPath::parse("a/b.txt").unwrap();
        assert_eq!(p.to_native(std::path::Path::new("C:/out")), std::path::PathBuf::from("C:/out/a/b.txt"));
    }
}
```

- [ ] **Step 3: 运行测试，确认失败**

Run: `cargo test -p zex-core path::tests`
Expected: 编译失败，`ArcPath` / `PathError` 未定义

- [ ] **Step 4: 实现 `path.rs`、`error.rs`、`entry.rs`**

`path.rs` 要点：

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError { Traversal, Absolute, Reserved, Invalid }

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ArcPath(String);

impl ArcPath {
    pub fn parse(raw: &str) -> Result<Self, PathError> { /* 见下 */ }
    pub fn as_str(&self) -> &str { &self.0 }
    pub fn to_native(&self, dest: &std::path::Path) -> std::path::PathBuf { /* 逐段 push */ }
}
```

解析规则，按顺序执行：

1. 含 `\0` → `Invalid`；空串或全是分隔符 → `Invalid`
2. 把 `\` 统一成 `/`
3. 以 `/` 开头，或匹配 `^[A-Za-z]:`，或以 `//` 开头 → `Absolute`
4. 按 `/` 切分，丢弃空段与 `.`；遇到 `..` → `Traversal`
5. 对最后一段（去扩展名后）转大写，命中 `CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9]` → `Reserved`
6. 结果为空 → `Invalid`

`error.rs`：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ErrorKind { WrongPassword, Corrupt, Unsupported, UnsafePath, Io, Cancelled, LimitExceeded }

#[derive(Debug)]
pub struct ArchiveError { pub kind: ErrorKind, pub entry: Option<String>, pub detail: String }

impl ArchiveError {
    pub fn new(kind: ErrorKind, detail: impl Into<String>) -> Self { /* entry: None */ }
    pub fn with_entry(mut self, entry: impl Into<String>) -> Self { /* set entry */ }
}

impl std::fmt::Display for ArchiveError { /* "kind: detail" */ }
impl std::error::Error for ArchiveError {}
```

`entry.rs`：

```rust
#[derive(Debug, Clone, serde::Serialize)]
pub struct Entry {
    pub path: ArcPath,
    pub size: u64,
    pub compressed: Option<u64>,
    pub mtime: Option<i64>,
    pub is_dir: bool,
    pub encrypted: bool,
}
```

- [ ] **Step 5: 运行测试，确认通过**

Run: `cargo test -p zex-core path::tests`
Expected: 7 passed

- [ ] **Step 6: 提交**

```bash
git add Cargo.toml rust-toolchain.toml .gitignore LICENSE-MIT LICENSE-APACHE README.md crates/zex-core
git commit -m "feat(core): workspace skeleton and path safety"
```

---

## Task 2: 格式魔数探测

**Files:**
- Create: `crates/zex-core/src/detect.rs`
- Modify: `crates/zex-core/src/lib.rs`
- Test: `crates/zex-core/src/detect.rs`

**Interfaces:**
- Produces: `zex_core::detect::Format`、`zex_core::detect::detect(head: &[u8]) -> Option<Format>`
- `Format` 变体：`Zip`、`Tar`、`Rar4`、`Rar5`、`SevenZ`、`Gzip`、`Bzip2`、`Xz`、`Zstd`、`Iso`

- [ ] **Step 1: 写失败的测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_zip() {
        assert_eq!(detect(b"PK\x03\x04rest"), Some(Format::Zip));
    }

    #[test]
    fn detects_rarr5() {
        assert_eq!(detect(b"Rar!\x1a\x07\x01\x00"), Some(Format::Rar5));
    }

    #[test]
    fn detects_tar_by_ustar_at_257() {
        let mut buf = vec![0u8; 512];
        buf[257..262].copy_from_slice(b"ustar");
        assert_eq!(detect(&buf), Some(Format::Tar));
    }

    #[test]
    fn short_buffer_is_not_tar() {
        let mut buf = vec![0u8; 200];
        buf[100..105].copy_from_slice(b"ustar");
        assert_eq!(detect(&buf), None);
    }

    #[test]
    fn unknown_returns_none() {
        assert_eq!(detect(b"hello world"), None);
    }
}
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p zex-core detect::tests`
Expected: 编译失败，`detect` 未定义

- [ ] **Step 3: 实现 `detect.rs`**

魔数表（`head` 至少 8 字节才判断魔数；tar 需要 ≥ 262 字节）：

| 格式 | 偏移 | 字节 |
|---|---|---|
| Zip | 0 | `50 4B 03 04` 或 `50 4B 05 06` 或 `50 4B 07 08` |
| Rar4 | 0 | `52 61 72 21 1A 07 00` |
| Rar5 | 0 | `52 61 72 21 1A 07 01 00` |
| SevenZ | 0 | `37 7A BC AF 27 1C` |
| Gzip | 0 | `1F 8B` |
| Bzip2 | 0 | `42 5A 68` |
| Xz | 0 | `FD 37 7A 58 5A 00` |
| Zstd | 0 | `28 B5 2F FD` |
| Iso | 0x8001 | `43 44 30 30 31`（`head` 需 ≥ 0x8006） |
| Tar | 257 | `75 73 74 61 72` |

- [ ] **Step 4: 运行测试，确认通过**

Run: `cargo test -p zex-core detect::tests`
Expected: 5 passed

- [ ] **Step 5: 提交**

```bash
git add crates/zex-core/src/detect.rs crates/zex-core/src/lib.rs
git commit -m "feat(core): magic-byte format detection"
```

---

## Task 3: 文件名编码打分与解码

**Files:**
- Create: `crates/zex-core/src/encoding.rs`
- Modify: `crates/zex-core/src/lib.rs`
- Test: `crates/zex-core/src/encoding.rs`

**Interfaces:**
- Produces:
  - `zex_core::encoding::Encoding { Utf8, Gbk, Big5, ShiftJis, Cp437 }`
  - `guess_encoding(names: &[Vec<u8>], utf8_flag: bool) -> (Encoding, f32)`，第二项为置信度 0.0–1.0
  - `decode_name(raw: &[u8], enc: Encoding) -> String`

- [ ] **Step 1: 写失败的测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn gbk(s: &str) -> Vec<u8> {
        encoding_rs::GBK.encode(s).0.into_owned()
    }

    #[test]
    fn utf8_flag_wins_even_with_cjk() {
        let names = vec!["中文.txt".as_bytes().to_vec()];
        assert_eq!(guess_encoding(&names, true).0, Encoding::Utf8);
    }

    #[test]
    fn pure_ascii_is_utf8() {
        let names = vec![b"readme.txt".to_vec()];
        assert_eq!(guess_encoding(&names, false).0, Encoding::Utf8);
    }

    #[test]
    fn gbk_names_without_flag_are_detected() {
        let names = vec![gbk("会议记录.docx"), gbk("报价单_终版.xlsx"), gbk("设计稿/首页.png")];
        assert_eq!(guess_encoding(&names, false).0, Encoding::Gbk);
    }

    #[test]
    fn decode_gbk_produces_chinese() {
        assert_eq!(decode_name(&gbk("合同扫描件.pdf"), Encoding::Gbk), "合同扫描件.pdf");
    }

    #[test]
    fn cp437_fallback_decodes_top_bit_bytes() {
        assert_eq!(decode_name(&[0x82, 0x2E, 0x74, 0x78, 0x74], Encoding::Cp437), "é.txt");
    }

    #[test]
    fn invalid_utf8_without_hint_falls_back_and_never_panics() {
        let names = vec![vec![0xFF, 0xFE, 0x00]];
        let (enc, _) = guess_encoding(&names, false);
        let _ = decode_name(&names[0], enc);
    }
}
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p zex-core encoding::tests`
Expected: 编译失败

- [ ] **Step 3: 实现 `encoding.rs`**

算法（不用统计模型，保证确定性）：

1. 若 `utf8_flag` 为真 → `Encoding::Utf8`
2. 若所有名字都是合法 UTF-8 且全为 ASCII → `Encoding::Utf8`
3. 若所有名字都合法 UTF-8 且含非 ASCII → `Encoding::Utf8`（现代 ZIP 常见）
4. 否则逐一给候选 `[Gbk, Big5, ShiftJis, Cp437]` 解码全部名字并打分：
   - `+1.0` 每个落在 `U+4E00..=U+9FFF`、`U+3040..=U+30FF`、`U+AC00..=U+D7AF` 的字符
   - `-5.0` 每个 `U+FFFD`
   - `-2.0` 每个 `< U+0020` 的控制字符（`\t` 除外）
   - 总分除以总字符数，截断到 `0.0..=1.0`
5. 取最高分；同分按 `Gbk > Cp437 > Big5 > ShiftJis` 优先级
6. 最高分 `<= 0.0` 时返回 `Cp437`

`decode_name`：`Utf8` 用 `std::str::from_utf8` → 失败走 `String::from_utf8_lossy`；其余用 `encoding_rs` 的 `decode_without_bom_handling_and_without_replacement`，失败再退回 `decode`。

- [ ] **Step 4: 运行测试，确认通过**

Run: `cargo test -p zex-core encoding::tests`
Expected: 6 passed

- [ ] **Step 5: 提交**

```bash
git add crates/zex-core/src/encoding.rs crates/zex-core/src/lib.rs
git commit -m "feat(core): deterministic filename encoding detection"
```

---

## Task 4: ZIP 读取器

**Files:**
- Create: `crates/zex-core/src/reader.rs`
- Create: `crates/zex-formats/Cargo.toml`、`crates/zex-formats/src/lib.rs`、`src/zip_fmt.rs`
- Modify: 根 `Cargo.toml`（`members` 增加 `"crates/zex-formats"`）
- Create: `crates/zex-formats/tests/support/mod.rs`（测试用最小 ZIP 构造器）
- Test: `crates/zex-formats/tests/zip_reader.rs`

**Interfaces:**
- Consumes: `Entry`、`ArcPath`、`ArchiveError`、`guess_encoding`、`decode_name`
- Produces:
  - `zex_core::reader::ArchiveReader` trait，并在 `zex-core/src/lib.rs` 里 `pub use reader::ArchiveReader;`：

```rust
pub trait ArchiveReader {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError>;
    fn read_entry(&mut self, path: &ArcPath, out: &mut dyn std::io::Write) -> Result<(), ArchiveError>;
    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError>;
}
```

  - `zex_formats::zip_fmt::ZipReader::open(path: &Path) -> Result<ZipReader, ArchiveError>`
  - `ZipReader::detected_encoding() -> Encoding`

- [ ] **Step 1: 写测试用 ZIP 构造器**

`crates/zex-formats/tests/support/mod.rs` 提供一个只做 stored（不压缩）的最小 ZIP 写入器，目的是能控制文件名的**原始字节**（GBK、`../evil`、`CON`），这是用 `zip` crate 写不出来的：

```rust
pub fn make_zip(entries: &[(&[u8], &[u8])]) -> Vec<u8> { /* local headers + central dir + EOCD */ }
pub fn make_truncated_zip() -> Vec<u8> { /* 取 make_zip 结果的前 20 字节 */ }
```

实现要点：CRC32 用 `crc32fast`；local header 签名 `PK\x03\x04`，version 20，flag 0（不设 UTF-8 位），method 0，压缩前后大小相等；central directory 签名 `PK\x01\x02`；EOCD 签名 `PK\x05\x06`。全部小端。

- [ ] **Step 2: 写失败的测试**

```rust
// crates/zex-formats/tests/zip_reader.rs
use std::io::Write;

use zex_core::encoding::Encoding;
use zex_core::{ArchiveReader, ArcPath, ErrorKind};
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
    let data = r.read_entry_bytes(&ArcPath::parse("a.txt").unwrap()).unwrap();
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
```

`crates/zex-formats/Cargo.toml` 需要：

```toml
[dev-dependencies]
tempfile.workspace = true
encoding_rs.workspace = true
crc32fast.workspace = true
```

- [ ] **Step 3: 运行测试，确认失败**

Run: `cargo test -p zex-formats --test zip_reader`
Expected: 编译失败

- [ ] **Step 4: 实现 `reader.rs` 与 `zip_fmt.rs`**

`ZipReader` 持有一个临时目录 + 物化后的 `zip::ZipArchive<std::fs::File>`（`zip` crate 需要 `Seek`，不能边读边解压流）。`entries()` 首次调用时：

1. 遍历所有索引，取 `name_raw()` 收集原始字节
2. `guess_encoding(&raw_names, any_entry_has_utf8_flag)` 得到编码
3. 逐个 `decode_name` → `ArcPath::parse`；失败映射为 `ArchiveError { kind: UnsafePath, entry: Some(raw_lossy), .. }`
4. 组装 `Entry`：`size()`、`compressed_size()`、`last_modified().and_then(|d| d.to_time()).map(|t| t.unix_timestamp())`、`is_dir()`、`encrypted()`

`open()` 任何 `zip::result::ZipError` → `ErrorKind::Corrupt`；IO 错误 → `Io`。加密条目在 P0 只在列表上标记 `encrypted: true`，读取时返回 `Unsupported`。

- [ ] **Step 5: 运行测试，确认通过**

Run: `cargo test -p zex-formats --test zip_reader`
Expected: 5 passed

- [ ] **Step 6: 提交**

```bash
git add crates/zex-core/src/reader.rs crates/zex-core/tests crates/zex-formats
git commit -m "feat(formats): zip reader with encoding detection and path validation"
```

---

## Task 5: TAR 读取器

**Files:**
- Create: `crates/zex-formats/src/tar_fmt.rs`
- Modify: `crates/zex-formats/src/lib.rs`
- Test: `crates/zex-formats/src/tar_fmt.rs`

**Interfaces:**
- Produces: `zex_formats::tar_fmt::TarReader::open(path: &Path) -> Result<TarReader, ArchiveError>`，实现 `ArchiveReader`
- 与 `ZipReader` 相同的 `detected_encoding()` 方法

- [ ] **Step 1: 写失败的测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use zex_core::ArchiveReader;
    use std::io::Write;

    fn write_tar(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, *data).unwrap();
        }
        let bytes = builder.into_inner().unwrap();
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&bytes).unwrap();
        f
    }

    #[test]
    fn lists_tar_entries() {
        let f = write_tar(&[("a.txt", b"aaa"), ("dir/b.txt", b"bb")]);
        let mut r = TarReader::open(f.path()).unwrap();
        let entries = r.entries().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path.as_str(), "a.txt");
        assert_eq!(entries[0].size, 3);
        assert_eq!(entries[1].path.as_str(), "dir/b.txt");
    }

    #[test]
    fn reads_tar_entry_bytes() {
        let f = write_tar(&[("a.txt", b"hello")]);
        let mut r = TarReader::open(f.path()).unwrap();
        assert_eq!(r.read_entry_bytes(&ArcPath::parse("a.txt").unwrap()).unwrap(), b"hello");
    }

    #[test]
    fn traversal_entry_in_tar_is_rejected() {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.as_old_mut().name[..10].copy_from_slice(b"../evil.tx");
        header.set_cksum();
        builder.append(&header, &b"x"[..]).unwrap();
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&builder.into_inner().unwrap()).unwrap();

        let mut r = TarReader::open(f.path()).unwrap();
        assert!(matches!(r.entries(), Err(e) if e.kind == ErrorKind::UnsafePath));
    }
}
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p zex-formats tar_fmt::tests`
Expected: 编译失败

- [ ] **Step 3: 实现 `tar_fmt.rs`**

`TarReader` 打开文件后，`entries()` 用 `tar::Archive::entries()` 遍历，`entry.path_bytes()` 取原始名，走与 ZIP 相同的编码探测与 `ArcPath::parse`。`read_entry` 按路径匹配后重扫一遍（TAR 不能随机寻址）。

`detected_encoding()` 在 `entries()` 后可用；TAR 没有 UTF-8 标志，一律按 `utf8_flag = false` 走探测，全 ASCII 时得到 `Utf8`。

- [ ] **Step 4: 运行测试，确认通过**

Run: `cargo test -p zex-formats tar_fmt::tests`
Expected: 3 passed

- [ ] **Step 5: 提交**

```bash
git add crates/zex-formats/src/tar_fmt.rs crates/zex-formats/src/lib.rs
git commit -m "feat(formats): tar reader"
```

---

## Task 6: 限额、进度与取消

**Files:**
- Create: `crates/zex-core/src/progress.rs`、`crates/zex-core/src/limits.rs`
- Modify: `crates/zex-core/src/lib.rs`
- Test: `crates/zex-core/src/limits.rs`、`src/progress.rs`

**Interfaces:**
- Produces:
  - `zex_core::progress::ProgressSink` trait：`fn on_entry(&self, path: &str)`、`fn on_bytes(&self, n: u64)`、`fn on_done(&self)`
  - `zex_core::progress::CancelToken`：`new()`、`cancel()`、`is_cancelled() -> bool`、`check() -> Result<(), ArchiveError>`
  - `zex_core::limits::Limits { max_total_bytes: u64, max_ratio: f64, max_entries: usize }`，实现 `Default`，默认 `16 GiB / 200.0 / 100_000`
  - `Limits::check_entry(&self, entries_so_far: usize, total_so_far: u64, entry_size: u64, compressed: Option<u64>) -> Result<(), ArchiveError>`

- [ ] **Step 1: 写失败的测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_limits_accept_normal_archive() {
        let l = Limits::default();
        assert!(l.check_entry(10, 1_000_000, 500, Some(400)).is_ok());
    }

    #[test]
    fn entry_count_limit_triggers() {
        let l = Limits { max_entries: 3, ..Default::default() };
        let err = l.check_entry(3, 0, 1, None).unwrap_err();
        assert_eq!(err.kind, ErrorKind::LimitExceeded);
    }

    #[test]
    fn total_size_limit_triggers() {
        let l = Limits { max_total_bytes: 100, ..Default::default() };
        assert!(l.check_entry(0, 90, 20, None).is_err());
    }

    #[test]
    fn ratio_limit_triggers() {
        let l = Limits { max_ratio: 10.0, ..Default::default() };
        assert!(l.check_entry(0, 0, 1_000, Some(1)).is_err());
    }

    #[test]
    fn cancel_token_is_sticky() {
        let t = CancelToken::new();
        assert!(t.check().is_ok());
        t.cancel();
        assert!(t.is_cancelled());
        assert_eq!(t.check().unwrap_err().kind, ErrorKind::Cancelled);
    }
}
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p zex-core limits::tests`
Expected: 编译失败

- [ ] **Step 3: 实现**

`Limits::check_entry` 依次判断：条目数超过 `max_entries` → `LimitExceeded`（detail 写 `entries`）；累计大小 + 本条超过 `max_total_bytes` → `LimitExceeded`；`compressed > 0` 时 `entry_size as f64 / compressed as f64 > max_ratio` → `LimitExceeded`（detail 写 `ratio`）。

`CancelToken` 用 `Arc<AtomicBool>`，`clone()` 共享同一标志。

`ProgressSink` 提供 `NoopProgress` 空实现，供测试与 CLI 使用。

- [ ] **Step 4: 运行测试，确认通过**

Run: `cargo test -p zex-core limits::tests`
Expected: 5 passed

- [ ] **Step 5: 提交**

```bash
git add crates/zex-core/src/limits.rs crates/zex-core/src/progress.rs crates/zex-core/src/lib.rs
git commit -m "feat(core): extraction limits, progress sink and cancellation"
```

---

## Task 7: 解压管线

**Files:**
- Create: `crates/zex-core/src/extract.rs`
- Modify: `crates/zex-core/src/lib.rs`
- Test: `crates/zex-core/tests/extract_pipeline.rs`

**Interfaces:**
- Consumes: `ArchiveReader`、`Limits`、`CancelToken`、`ProgressSink`、`Limits`、`Entry`
- Produces:

```rust
pub enum ConflictPolicy { Overwrite, Skip, Rename }

pub struct ExtractOptions {
    pub dest: std::path::PathBuf,
    pub conflict: ConflictPolicy,
    pub limits: Limits,
    pub preserve_mtime: bool,
}

pub struct ExtractReport {
    pub written: usize,
    pub skipped: usize,
    pub bytes: u64,
    pub renamed: Vec<(String, String)>,
}

pub fn extract(
    reader: &mut dyn ArchiveReader,
    entries: &[Entry],
    opts: &ExtractOptions,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<ExtractReport, ArchiveError>
```

`ExtractReport` 与 `Entry` 一样派生 `serde::Serialize`，供 Tauri 命令直接返回。

- [ ] **Step 1: 写失败的测试**

```rust
use std::collections::HashMap;

use zex_core::extract::{extract, ConflictPolicy, ExtractOptions};
use zex_core::progress::{CancelToken, NoopProgress, ProgressSink};
use zex_core::{ArchiveError, ArchiveReader, ArcPath, Entry, ErrorKind};

struct FakeReader {
    files: HashMap<String, Vec<u8>>,
    fail_on: Option<String>,
}

impl FakeReader {
    fn new(files: impl IntoIterator<Item = (&'static str, Vec<u8>)>) -> Self {
        Self { files: files.into_iter().map(|(k, v)| (k.to_string(), v)).collect(), fail_on: None }
    }

    fn failing_on(mut self, path: &str) -> Self {
        self.fail_on = Some(path.to_string());
        self
    }
}

impl ArchiveReader for FakeReader {
    fn entries(&mut self) -> Result<Vec<Entry>, ArchiveError> { unimplemented!() }

    fn read_entry(&mut self, path: &ArcPath, out: &mut dyn std::io::Write) -> Result<(), ArchiveError> {
        if self.fail_on.as_deref() == Some(path.as_str()) {
            return Err(ArchiveError::new(ErrorKind::Corrupt, "fixture"));
        }
        out.write_all(self.files.get(path.as_str()).unwrap()).unwrap();
        Ok(())
    }

    fn read_entry_bytes(&mut self, path: &ArcPath) -> Result<Vec<u8>, ArchiveError> {
        Ok(self.files.get(path.as_str()).unwrap().clone())
    }
}

struct CancelAfterFirstBytes(CancelToken);

impl ProgressSink for CancelAfterFirstBytes {
    fn on_entry(&self, _path: &str) {}
    fn on_bytes(&self, _n: u64) { self.0.cancel(); }
    fn on_done(&self) {}
}

fn entry(path: &str, size: u64) -> Entry {
    Entry { path: ArcPath::parse(path).unwrap(), size, compressed: Some(size / 2), mtime: None, is_dir: false, encrypted: false }
}

fn opts(dest: &std::path::Path, conflict: ConflictPolicy) -> ExtractOptions {
    ExtractOptions { dest: dest.to_path_buf(), conflict, limits: Default::default(), preserve_mtime: false }
}

#[test]
fn writes_files_under_destination() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = FakeReader::new([("a.txt", b"aaa".to_vec()), ("dir/b.txt", b"bb".to_vec())]);
    let entries = vec![entry("a.txt", 3), entry("dir/b.txt", 2)];
    let report = extract(&mut reader, &entries, &opts(dir.path(), ConflictPolicy::Overwrite), &NoopProgress, &CancelToken::new()).unwrap();
    assert_eq!(report.written, 2);
    assert_eq!(std::fs::read_to_string(dir.path().join("a.txt")).unwrap(), "aaa");
    assert_eq!(std::fs::read_to_string(dir.path().join("dir/b.txt")).unwrap(), "bb");
}

#[test]
fn skip_leaves_existing_file_untouched() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new".to_vec())]);
    let report = extract(&mut reader, &[entry("a.txt", 3)], &opts(dir.path(), ConflictPolicy::Skip), &NoopProgress, &CancelToken::new()).unwrap();
    assert_eq!(report.skipped, 1);
    assert_eq!(std::fs::read_to_string(dir.path().join("a.txt")).unwrap(), "old");
}

#[test]
fn overwrite_replaces_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new".to_vec())]);
    extract(&mut reader, &[entry("a.txt", 3)], &opts(dir.path(), ConflictPolicy::Overwrite), &NoopProgress, &CancelToken::new()).unwrap();
    assert_eq!(std::fs::read_to_string(dir.path().join("a.txt")).unwrap(), "new");
}

#[test]
fn rename_creates_suffix_when_conflict() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "old").unwrap();
    let mut reader = FakeReader::new([("a.txt", b"new".to_vec())]);
    let report = extract(&mut reader, &[entry("a.txt", 3)], &opts(dir.path(), ConflictPolicy::Rename), &NoopProgress, &CancelToken::new()).unwrap();
    assert_eq!(report.renamed, vec![("a.txt".to_string(), "a (1).txt".to_string())]);
    assert_eq!(std::fs::read_to_string(dir.path().join("a (1).txt")).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(dir.path().join("a.txt")).unwrap(), "old");
}

#[test]
fn cancel_midway_leaves_no_partial_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut reader = FakeReader::new([("a.txt", b"aaa".to_vec()), ("b.txt", b"bbb".to_vec())]);
    let entries = vec![entry("a.txt", 3), entry("b.txt", 3)];
    let token = CancelToken::new();
    let sink = CancelAfterFirstBytes(token.clone());
    let err = extract(&mut reader, &entries, &opts(dir.path(), ConflictPolicy::Overwrite), &sink, &token).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn corrupted_source_cleans_up_partial_output() {
    let dir = tempfile::tempdir().unwrap();
    let reader = FakeReader::new([("a.txt", b"aaa".to_vec()), ("b.txt", b"bbb".to_vec())]).failing_on("b.txt");
    let mut reader = reader;
    let entries = vec![entry("a.txt", 3), entry("b.txt", 3)];
    let err = extract(&mut reader, &entries, &opts(dir.path(), ConflictPolicy::Overwrite), &NoopProgress, &CancelToken::new()).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Corrupt);
    assert!(!dir.path().join("a.txt").exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
```

> 路径安全不在这里测：`Entry.path` 是 `ArcPath`，构造它就已经过了 Task 1 的校验，解压管线拿不到非法路径。恶意条目的防线在解析层（Task 1）与读取层（Task 4 的 `traversal_entry_is_rejected`）。

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p zex-core --test extract_pipeline`
Expected: 编译失败

- [ ] **Step 3: 实现 `extract.rs`**

流程：

1. 对每个 entry：`cancel.check()?`；`limits.check_entry(...)?`
2. 路径 → `to_native(dest)`；在 Windows 上若绝对路径长度 > 259 加 `\\?\` 前缀
3. 冲突处理：目标存在时按策略 `Skip` / `Overwrite` / `Rename`（追加 ` (n)` 到主文件名，保留扩展名）
4. 创建父目录；目录条目只建目录
5. 以 `File::create` 打开目标，通过 `read_entry` 流式写入；每写 64 KiB 调一次 `cancel.check()?` 与 `progress.on_bytes(n)`
6. 记录已写路径到 `Vec<PathBuf>`；任一步失败或取消，逆序删除本次新建的文件（**不删**原本已存在的文件）
7. 成功时 `progress.on_done()`

`preserve_mtime` 在 P0 只对 TAR 生效（`filetime` 依赖不引入，改为在 `ExtractOptions` 中保留字段但忽略，并在文档注释写明）。权限位（Unix mode / Windows ACL）P0 不处理，P1 随 tar 权限保留一起补。

- [ ] **Step 4: 运行测试，确认通过**

Run: `cargo test -p zex-core --test extract_pipeline`
Expected: 6 passed

- [ ] **Step 5: 提交**

```bash
git add crates/zex-core/src/extract.rs crates/zex-core/src/lib.rs crates/zex-core/tests/extract_pipeline.rs
git commit -m "feat(core): extraction pipeline with conflicts, limits and cleanup"
```

---

## Task 8: Tauri 壳与命令层

**Files:**
- Create: `apps/desktop/src-tauri/Cargo.toml`、`build.rs`、`tauri.conf.json`、`src/main.rs`、`src/lib.rs`、`src/commands.rs`、`src/service.rs`
- Create: `apps/desktop/package.json`、`index.html`、`vite.config.ts`、`tsconfig.json`、`src/main.tsx`、`src/App.tsx`
- Modify: 根 `Cargo.toml`（`members` 增加 `"apps/desktop/src-tauri"`）
- Test: `apps/desktop/src-tauri/src/service.rs`

**Interfaces:**
- Consumes: `zex-core`、`zex-formats`
- Produces:
  - Tauri 命令 `list_entries(path: String) -> Result<ArchiveListing, ArchiveErrorDto>`
  - Tauri 命令 `extract_archive(path: String, request: ExtractRequest) -> Result<ExtractReport, ArchiveErrorDto>`
  - Tauri 命令 `cancel_extract(state: tauri::State<AppState>) -> Result<(), String>`
  - `AppState { cancel: std::sync::Mutex<Option<zex_core::progress::CancelToken>> }`
  - `service::open_reader(path: &Path) -> Result<Box<dyn ArchiveReader>, ArchiveError>`
  - `service::list(path: &Path) -> Result<ArchiveListing, ArchiveError>`

```rust
#[derive(serde::Serialize)]
pub struct ArchiveListing {
    pub path: String,
    pub format: String,
    pub encoding: String,
    pub entries: Vec<zex_core::Entry>,
}

#[derive(serde::Serialize)]
pub struct ArchiveErrorDto {
    pub kind: String,          // ErrorKind 的变体名，前端用 errors.<kind> 查文案
    pub entry: Option<String>, // 出错条目，可为 null
}
// detail 只写日志，不进这个结构体
```

- [ ] **Step 1: 写失败的服务层测试**

在 `service.rs` 中测试：给一个临时 ZIP 文件，`list()` 返回正确格式名 `"zip"`、编码 `"utf-8"` 或 `"gbk"`、条目数；给 DOT 文件返回 `Unsupported`。

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p zex-arch-app service::tests`
Expected: 编译失败（crate 尚未建）

- [ ] **Step 3: 建 Tauri 壳**

`apps/desktop/src-tauri/Cargo.toml` 的包名固定为 `zex-arch-app`（后续命令都用 `-p zex-arch-app`）：

```toml
[package]
name = "zex-arch-app"
version.workspace = true
edition.workspace = true
license.workspace = true

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
serde.workspace = true
serde_json.workspace = true
zex-core.workspace = true
zex-formats.workspace = true
```

`tauri.conf.json` 要点：

```json
{
  "productName": "ZexArch",
  "identifier": "com.sutonzex.zexarch",
  "build": { "beforeDevCommand": "npm run dev", "devUrl": "http://localhost:1420", "beforeBuildCommand": "npm run build", "frontendDist": "../dist" },
  "app": { "windows": [{ "title": "ZexArch", "width": 1100, "height": 720, "minWidth": 860, "minHeight": 520, "decorations": false }] },
  "bundle": { "targets": ["nsis"], "windows": { "nsis": { "installMode": "currentUser" } } }
}
```

`lib.rs` 注册命令：

```rust
tauri::Builder::default()
    .invoke_handler(tauri::generate_handler![commands::list_entries, commands::extract_archive])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
```

`extract_archive` 在 `tauri::async_runtime::spawn_blocking` 中执行，通过 `app.emit("extract://progress", ProgressEvent { done, total, current })` 推送，节流到最多每 33 ms 一次。

进入命令时把新的 `CancelToken` 存入 `AppState.cancel`，任务结束（成功、失败或取消）后清空；`cancel_extract` 取出当前 token 并调用 `cancel()`。P0 只支持 `ConflictPolicy::{Overwrite, Skip}` 从界面传入；`Rename` 保留在核心层。

- [ ] **Step 4: 运行测试，确认通过**

Run: `cargo test -p zex-arch-app service::tests`
Expected: 2 passed

- [ ] **Step 5: 提交**

```bash
git add apps/desktop/src-tauri apps/desktop/package.json apps/desktop/index.html apps/desktop/vite.config.ts apps/desktop/tsconfig.json apps/desktop/src/main.tsx apps/desktop/src/App.tsx
git commit -m "feat(app): tauri shell with list and extract commands"
```

---

## Task 9: 主题系统

**Files:**
- Create: `apps/desktop/src/styles/tokens.css`、`src/styles/global.css`、`src/theme/ThemeProvider.tsx`
- Modify: `src/App.tsx`、`src/main.tsx`
- Test: `apps/desktop/src/theme/ThemeProvider.test.tsx`

**Interfaces:**
- Produces: `ThemeProvider`、`useTheme()` → `{ mode: 'system' | 'light' | 'dark', resolved: 'light' | 'dark', setMode(mode) }`
- CSS 变量前缀 `--zx-`，根节点 `data-theme="light|dark"`

- [ ] **Step 1: 写失败的测试**

```tsx
import { render, screen } from '@testing-library/react';
import { ThemeProvider, useTheme } from './ThemeProvider';

function Probe() {
  const { resolved, setMode } = useTheme();
  return <button onClick={() => setMode('dark')}>{resolved}</button>;
}

it('defaults to system preference', () => {
  window.matchMedia = () => ({ matches: true, addEventListener() {}, removeEventListener() {} }) as any;
  render(<ThemeProvider><Probe /></ThemeProvider>);
  expect(screen.getByRole('button')).toHaveTextContent('dark');
  expect(document.documentElement.dataset.theme).toBe('dark');
});

it('manual mode overrides system', () => {
  render(<ThemeProvider><Probe /></ThemeProvider>);
  screen.getByRole('button').click();
  expect(document.documentElement.dataset.theme).toBe('dark');
  expect(localStorage.getItem('zx.theme')).toBe('dark');
});
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `npm test -- --run ThemeProvider`
Expected: 找不到模块

- [ ] **Step 3: 实现**

`tokens.css` 定义 `:root[data-theme='light']` 与 `:root[data-theme='dark']` 两套 `--zx-*` 变量，取值照设计文档 §8：

```css
:root[data-theme='light'] {
  --zx-bg: #F3F3F3; --zx-panel: #FFFFFF; --zx-border: #E4E4E4;
  --zx-text: #1B1B1B; --zx-text-2: #6E6E6E; --zx-accent: #0F62C8;
  --zx-row-h: 32px; --zx-radius: 8px;
}
:root[data-theme='dark'] {
  --zx-bg: #0E1114; --zx-panel: #14181C; --zx-border: #232A31;
  --zx-text: #E6EAEE; --zx-text-2: #8D97A2; --zx-accent: #E8A33D;
  --zx-row-h: 32px; --zx-radius: 8px;
}
```

`ThemeProvider` 读取 `localStorage['zx.theme']`，缺省 `system`；`system` 模式监听 `matchMedia('(prefers-color-scheme: dark)')` 的 `change`；写入 `document.documentElement.dataset.theme`。

- [ ] **Step 4: 运行测试，确认通过**

Run: `npm test -- --run ThemeProvider`
Expected: 2 passed

- [ ] **Step 5: 提交**

```bash
git add apps/desktop/src/styles apps/desktop/src/theme apps/desktop/src/App.tsx apps/desktop/src/main.tsx
git commit -m "feat(ui): design tokens and theme provider"
```

---

## Task 10: i18n 脚手架

**Files:**
- Create: `apps/desktop/src/i18n/index.ts`、`src/i18n/locales/zh-CN.json`、`src/i18n/locales/en.json`、`src/i18n/parity.test.ts`
- Modify: `src/main.tsx`

**Interfaces:**
- Produces: `i18n` 实例、`useT() -> (key: string, vars?) => string`
- 命名空间：`common`、`archive`、`settings`、`errors`

- [ ] **Step 1: 写失败的键集合校验测试**

```ts
import zh from './locales/zh-CN.json';
import en from './locales/en.json';

function flatten(obj: any, prefix = ''): string[] {
  return Object.entries(obj).flatMap(([k, v]) =>
    typeof v === 'object' ? flatten(v, `${prefix}${k}.`) : [`${prefix}${k}`]
  );
}

it('en has exactly the same keys as zh-CN', () => {
  expect(flatten(en).sort()).toEqual(flatten(zh).sort());
});
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `npm test -- --run parity`
Expected: 找不到 JSON

- [ ] **Step 3: 建语言包**

`zh-CN.json` 至少这些键：

```json
{
  "common": { "open": "打开", "extract": "解压到…", "cancel": "取消", "retry": "重试" },
  "archive": { "empty": "拖入一个压缩包，或点「打开」", "entries": "{{count}} 个项目", "compressedOf": "压缩率 {{pct}}%" },
  "settings": { "theme": "主题", "themeSystem": "跟随系统", "themeLight": "浅色", "themeDark": "深色", "language": "语言" },
  "errors": {
    "WrongPassword": "密码错误",
    "Corrupt": "压缩包已损坏",
    "Unsupported": "不支持的格式",
    "UnsafePath": "包内含有不安全路径",
    "Io": "文件读写失败",
    "Cancelled": "已取消",
    "LimitExceeded": "超出解压限额"
  }
}
```

`en.json` 同结构、同键数，英文文案。

- [ ] **Step 4: 运行测试，确认通过**

Run: `npm test -- --run parity`
Expected: 1 passed

- [ ] **Step 5: 提交**

```bash
git add apps/desktop/src/i18n apps/desktop/src/main.tsx
git commit -m "feat(ui): i18n scaffold with key parity test"
```

---

## Task 11: 主窗口文件表

**Files:**
- Create: `apps/desktop/src/components/Toolbar.tsx`、`FileTable.tsx`、`StatusBar.tsx`、`EmptyState.tsx`、`src/store/useArchiveStore.ts`、`src/lib/format.ts`
- Modify: `src/App.tsx`
- Test: `src/components/FileTable.test.tsx`

**Interfaces:**
- Consumes: `Entry`（来自 `lib/commands.ts` 的类型）、`useT()`
- Produces:
  - `computeWindow(itemCount: number, rowHeight: number, viewportHeight: number, overscan: number) -> { start: number; end: number }`
  - `FileTable({ entries }: { entries: Entry[] })`；行元素带 `data-row` 属性

- [ ] **Step 1: 写失败的窗口计算测试**

虚拟化在 jsdom 里量不到真实高度，直接测决定"同时渲染多少行"的纯函数，比测 DOM 可靠：

```ts
import { computeWindow } from './FileTable';

it('never returns more rows than viewport plus overscan', () => {
  const { start, end } = computeWindow(100_000, 32, 640, 12);
  expect(end - start).toBeLessThanOrEqual(20 + 12 * 2);
});

it('clamps at the end of the list', () => {
  const { start, end } = computeWindow(100_000, 32, 640, 12);
  expect(end).toBeLessThanOrEqual(100_000);
  expect(start).toBeGreaterThanOrEqual(0);
});

it('returns an empty window for an empty list', () => {
  expect(computeWindow(0, 32, 640, 12)).toEqual({ start: 0, end: 0 });
});
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `npm test -- --run FileTable`
Expected: 找不到模块

- [ ] **Step 3: 实现**

`FileTable` 用 `useVirtualizer`，容器高度撑满，`estimateSize` = 32，`overscan` = 12。`computeWindow` 与虚拟化共用同一组常量，保证测试断言的就是实际渲染上限。

列：名称（flex）/ 大小（84px）/ 压缩后（84px）/ 压缩率（104px，含细条）/ 修改时间（116px）。数字列用 `tabular-nums` 右对齐。

`format.ts` 提供 `formatBytes(n, locale)`（B/KB/MB/GB，保留一位小数，按 locale 用小数点或逗号）与 `formatTime(unix, locale)`。

`Toolbar`：`解压到…`（主按钮）、`打开`、右侧主题与语言切换。`StatusBar` 显示条目数与合计。`EmptyState` 显示拖放提示。

- [ ] **Step 4: 运行测试，确认通过**

Run: `npm test -- --run FileTable`
Expected: 3 passed

- [ ] **Step 5: 提交**

```bash
git add apps/desktop/src/components apps/desktop/src/store apps/desktop/src/lib apps/desktop/src/App.tsx
git commit -m "feat(ui): virtualized archive table"
```

---

## Task 12: 打开与解压流程接线

**Files:**
- Create: `apps/desktop/src/lib/commands.ts`、`src/components/ProgressDialog.tsx`
- Modify: `src/App.tsx`、`src/store/useArchiveStore.ts`
- Test: `src/store/useArchiveStore.test.ts`

**Interfaces:**
- Consumes: Tauri 命令 `list_entries`、`extract_archive`、`cancel_extract`；事件 `extract://progress`
- Produces: store actions `openArchive(path)`、`extractTo(dest)`、`cancel()`

- [ ] **Step 1: 写失败的 store 测试**

用 mock 的 `invoke` 与事件订阅，测试：

1. `openArchive` 成功后 `entries` 被填充、`format` 正确
2. `openArchive` 失败时 `error.kind === 'Corrupt'`，`entries` 保持为空
3. 进度事件 `{ done: 5, total: 10 }` 后 `progress === 0.5`
4. `cancel()` 调用后 `status === 'cancelled'`

- [ ] **Step 2: 运行测试，确认失败**

Run: `npm test -- --run useArchiveStore`
Expected: 找不到模块

- [ ] **Step 3: 实现**

`commands.ts` 包一层 `invoke`，把 Rust 的 `{ kind, entry, detail }` 转成前端 `ArchiveError`，`detail` 只进 console，不进界面。

`ProgressDialog` 显示文件名、进度条、速度、取消按钮；完成后显示「打开文件夹」并在 3 秒后自动关闭（鼠标悬停暂停）。失败时保留窗口，显示 `errors.<Kind>` 文案与重试。

拖放：监听 `tauri://drag-drop`，把第一个 `.zip`/`.tar` 路径交给 `openArchive`。

- [ ] **Step 4: 运行测试，确认通过**

Run: `npm test -- --run useArchiveStore`
Expected: 4 passed

- [ ] **Step 5: 手动冒烟**

`npm run tauri dev`，打开一个含中文文件名的 ZIP，确认：列表显示正确中文、解压后文件名正确、取消后目标目录无残留。

- [ ] **Step 6: 提交**

```bash
git add apps/desktop/src/lib apps/desktop/src/components/ProgressDialog.tsx apps/desktop/src/store apps/desktop/src/App.tsx
git commit -m "feat(ui): open and extract flows with progress"
```

---

## Task 13: 图标生成管线

**Files:**
- Create: `tools/icon-gen/Cargo.toml`、`src/main.rs`、`assets/icon/parcel.svg`、`assets/icon/merge.svg`、`assets/icon/zipper.svg`
- Generated: `apps/desktop/src-tauri/icons/*`、`apps/desktop/public/app-icons/*`
- Test: `tools/icon-gen/src/main.rs`

**Interfaces:**
- Produces: `cargo run -p zex-icon-gen -- <svg> <out-dir>`，输出 `16/24/32/48/64/128/256` 的 PNG 与一个多尺寸 `.ico`

- [ ] **Step 1: 写失败的测试**

测试 `parse_sizes()` 返回 `[16, 24, 32, 48, 64, 128, 256]`，以及 `ico_from_pngs()` 生成的字节以 `00 00 01 00` 开头且包含 7 个目录项。

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p zex-icon-gen`
Expected: 编译失败

- [ ] **Step 3: 实现**

依赖 `resvg`、`tiny-skia`、`png`、`ico`。读取 SVG → 按尺寸渲染成 RGBA → 编码 PNG → 用 `ico` crate 打包成 `.ico`。

三套 SVG 按设计文档 §16.1 绘制（深色底 + 亮色主体）：

- 包裹：`#171B21` 圆角底，`#F2EFE7` 箱体，`#E8A33D` 封条
- 归并：`#171B21` 底，两条 `#6E8CA9` / `#7E9CB9` 横条，一条 `#E8A33D` 粗条
- 拉链：`#2A313A` 底，右下 `#E8A33D` 三角，斜向白色虚线

- [ ] **Step 4: 生成并验证**

Run:

```bash
cargo run -p zex-icon-gen -- assets/icon/parcel.svg apps/desktop/src-tauri/icons
cargo run -p zex-icon-gen -- assets/icon/merge.svg apps/desktop/public/app-icons/merge
cargo run -p zex-icon-gen -- assets/icon/zipper.svg apps/desktop/public/app-icons/zipper
```

Expected: `apps/desktop/src-tauri/icons/icon.ico` 存在且 ≥ 7 个尺寸；`icon.png` 为 1024×1024

- [ ] **Step 5: 提交**

```bash
git add tools/icon-gen assets/icon apps/desktop/src-tauri/icons apps/desktop/public/app-icons
git commit -m "feat(assets): icon generation pipeline and three app icons"
```

---

## Task 14: CI、README 与许可

**Files:**
- Create: `.github/workflows/ci.yml`
- Modify: `README.md`
- Test: CI 运行结果

- [ ] **Step 1: 写 CI**

```yaml
name: ci
on: [push, pull_request]
jobs:
  core:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { components: 'clippy,rustfmt' }
      - run: cargo fmt --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace
  ui:
    runs-on: windows-latest
    defaults: { run: { working-directory: apps/desktop } }
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with: { node-version: 22, cache: npm, cache-dependency-path: apps/desktop/package-lock.json }
      - run: npm ci
      - run: npm run typecheck
      - run: npm test -- --run
      - run: npm run build
```

- [ ] **Step 2: 写 README**

包含：一句话介绍、截图占位、构建步骤（`npm ci`、`npm run tauri dev`）、测试命令、格式支持表（标清 RAR 只读及其授权原因）、许可声明、`unrar-rs` 的 UnRAR 限制声明。

- [ ] **Step 3: 本地验证 CI 等价命令**

Run: `cargo fmt --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace`
Expected: 全绿

- [ ] **Step 4: 提交**

```bash
git add .github/workflows/ci.yml README.md
git commit -m "chore: CI, README and license notices"
```

---

## 完成标准

P0 完成时，以下全部为真：

- `cargo test --workspace` 全绿，`cargo clippy --workspace --all-targets -- -D warnings` 无告警
- `npm test` 全绿，`npm run build` 成功
- `npm run tauri dev` 启动后能拖入 ZIP 与 TAR，列表正确显示（含 GBK 中文名）
- 解压到指定目录后文件内容与文件名正确；取消后无残留
- 浅色 / 深色 / 跟随系统三档可切换，切换即时生效
- 中英文切换即时生效，缺键在开发模式下可见
- `npm run tauri build` 产出可安装的 NSIS 包，安装不需要管理员权限
