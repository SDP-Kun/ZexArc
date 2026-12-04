# egui 桌面壳迁移 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用 egui 0.38 / eframe 重建 ZexArch 桌面壳，复用 `zex-core` / `zex-formats`，产出无 WebView2 依赖的单 exe 绿色版。

**Architecture:** 新建 `crates/zex-app`（无 UI 依赖的服务层：列表、解压任务、设置、双击决策、单实例）与 `apps/desktop-egui`（eframe UI，后台线程 + mpsc 事件）。旧 Tauri 壳保留到 Task 11 验收后删除。

**Tech Stack:** Rust 1.100.1、egui/eframe 0.38、egui_extras 0.38、rfd、serde/serde_json、windows-sys、zex-core、zex-formats。

**Spec:** `docs/superpowers/specs/2026-12-04-egui-migration-design.md`

## Global Constraints

- workspace `rust-version = "1.100.1"`、`edition = "2021"` 保持不变；egui 0.38 要求 Rust 1.95+，已满足。
- 最终产物不得依赖 Tauri、WebView2、Node.js 或前端构建链。
- 服务层（`zex-app`）只返回 `ArchiveError` / `io::Error`，不产生用户可见文案；文案在 UI 层由 `i18n` 提供。
- 所有路径必须支持中文、空格与 Windows 长路径；落盘/打开前用 `\\?\` 前缀规范化。
- 绿色版不写注册表；文件关联与右键菜单留待后续批次。
- 设置文件 `schemaVersion` 保持 `1`；新增字段缺省按默认值读，未知字段忽略。
- 每个任务只跑本任务相关测试；`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 在 Task 11 统一跑一次。

## Review Focus

1. **中文文件名与 UI 字体**：归档内 GBK 文件名与中文界面不能显示方块；Task 5 的字体加载、Task 6 的表格渲染要在真实中文路径上验证。
2. **大归档滚动**：十万条目时只构建可见行，不能因 `TableBuilder` 一次性构建全部行而卡死；Task 6 需要一个计算可见区间的纯函数测试。
3. **解压取消与失败回滚**：取消后目标目录不留下本次新建的文件/临时文件；Task 2 用先取消的令牌验证。
4. **密码与编码一致**：列表用某个编码覆盖后，解压必须用同一编码，否则文件名对不上；Task 1/2 的接口必须把同一 `encoding` 参数传给列表与 reader。
5. **第二次启动转发**：路径含空格/中文时仍能送达第一个实例；Task 10 的管道测试用唯一管道名。
6. **设置损坏回退**：JSON 损坏、`schemaVersion` 不匹配、单字段类型错误都不能让应用启动失败；Task 3 覆盖。

---

### Task 1: `zex-app` crate 与归档列表 API

**Files:**
- Create: `crates/zex-app/Cargo.toml`
- Create: `crates/zex-app/src/lib.rs`
- Create: `crates/zex-app/src/archive.rs`
- Modify: `Cargo.toml`（members 加入 `crates/zex-app`）
- Test: `crates/zex-app/src/archive.rs` 内联 `#[cfg(test)]`

**Interfaces:**
- Produces:
  - `pub struct ArchiveListing { pub path: PathBuf, pub format: String, pub encoding: String, pub entries: Vec<zex_core::Entry> }`
  - `pub fn list_archive(path: &Path, password: Option<&str>, encoding: Option<&str>) -> Result<ArchiveListing, ArchiveError>`
  - `pub fn parse_encoding_slug(slug: Option<&str>) -> Result<zex_core::encoding::EncodingHint, ArchiveError>`
  - `pub fn encoding_slug(encoding: zex_core::encoding::Encoding) -> &'static str`
- 迁移来源：`apps/desktop/src-tauri/src/service.rs` 的 `ArchiveListing`、`OpenedArchive`、`open_reader`、`open_reader_with_encoding`、`list`、`list_with_encoding`、`parse_encoding_slug`、`encoding_slug`；删除所有 Tauri 类型。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn lists_zip_entries_with_reported_encoding() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.zip");
    // 用 zip crate 写入 a.txt 与 dir/b.txt，UTF-8 标志。
    let listing = list_archive(&path, None, None).unwrap();
    assert_eq!(listing.format, "zip");
    assert_eq!(listing.encoding, "utf-8");
    assert_eq!(listing.entries.len(), 2);
}

#[test]
fn rejects_unknown_encoding_slug() {
    assert!(parse_encoding_slug(Some("latin-9")).is_err());
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app archive::tests`
Expected: FAIL（crate 不存在 / `list_archive` 未定义）

- [ ] **Step 3: 实现**

从 `service.rs` 复制上述函数与 `OpenedArchive`，把 `ArchiveListing.path` 改为 `PathBuf`，把 `open_reader` 系列改为 `pub(crate)`，保留 `HEAD_LEN` 与扩展名回退逻辑。`Cargo.toml` 依赖 `zex-core`、`zex-formats`、`tempfile`（dev）、`zip`（dev）。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app archive::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add Cargo.toml crates/zex-app
git commit -m "feat(zex-app): add archive listing service"
```

---

### Task 2: 解压任务 API

**Files:**
- Create: `crates/zex-app/src/extract_job.rs`
- Modify: `crates/zex-app/src/lib.rs`（`pub mod extract_job;`）
- Test: `crates/zex-app/src/extract_job.rs` 内联测试

**Interfaces:**
- Consumes: `zex_core::extract::{extract, ConflictPolicy, ExtractOptions, ExtractReport}`、`zex_core::progress::{CancelToken, NoopProgress}`。
- Produces:
  - `pub struct ExtractRequest { pub archive: PathBuf, pub dest: PathBuf, pub conflict: ConflictPolicy, pub entries: Option<Vec<String>>, pub password: Option<String>, pub encoding: Option<String> }`
  - `pub enum ExtractProgress { Entry(String), Bytes(u64), Done }`
  - `pub fn run_extract(request: ExtractRequest, progress: &(dyn Fn(ExtractProgress) + Send + Sync), cancel: CancelToken) -> Result<ExtractReport, ArchiveError>`
  - `pub fn filter_entries(entries: Vec<Entry>, selection: Option<&[String]>) -> Result<Vec<Entry>, ArchiveError>`（从 `commands.rs` 迁移，含 `is_descendant`）
- 迁移来源：`commands.rs` 的 `ExtractRequest` 字段语义、`filter_entries`、`is_descendant`；`service::list_with_encoding` 与 `open_reader_with_encoding`。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn extracts_selected_entries_and_reports_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let archive = make_zip(&dir, &[("a.txt", b"hello"), ("dir/b.txt", b"world")]);
    let dest = dir.path().join("out");
    let seen = Mutex::new(Vec::new());
    let report = run_extract(
        ExtractRequest { archive, dest: dest.clone(), conflict: ConflictPolicy::Overwrite, entries: Some(vec!["dir/".into()]), password: None, encoding: None },
        &|event| seen.lock().unwrap().push(event),
        CancelToken::new(),
    ).unwrap();
    assert!(dest.join("dir/b.txt").exists());
    assert!(!dest.join("a.txt").exists());
    assert_eq!(report.bytes, 5);
    assert!(seen.lock().unwrap().iter().any(|e| matches!(e, ExtractProgress::Done)));
}

#[test]
fn cancelled_extract_leaves_no_new_files() {
    let dir = tempfile::tempdir().unwrap();
    let archive = make_zip(&dir, &[("a.txt", b"hello")]);
    let dest = dir.path().join("out");
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = run_extract(ExtractRequest { archive, dest: dest.clone(), conflict: ConflictPolicy::Overwrite, entries: None, password: None, encoding: None }, &|_| {}, cancel);
    assert!(result.is_err());
    assert!(!dest.join("a.txt").exists());
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app extract_job::tests`
Expected: FAIL（`run_extract` 未定义）

- [ ] **Step 3: 实现**

`run_extract` 先用 `list_archive` 拿条目 → `filter_entries` → 构造 `ExtractOptions { dest, conflict, password, limits: Limits::default(), preserve_mtime: false, encoding: parse_encoding_slug(...) }` → `open_reader_with_encoding` → `extract(reader, entries, &options, &ProgressAdapter, &cancel)`。`ProgressAdapter` 实现 `zex_core::progress::ProgressSink`，把事件转给闭包。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app extract_job::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add crates/zex-app/src/extract_job.rs crates/zex-app/src/lib.rs
git commit -m "feat(zex-app): add extraction job service"
```

---

### Task 3: 设置模型与 JSON 持久化

**Files:**
- Create: `crates/zex-app/src/settings.rs`
- Modify: `crates/zex-app/src/lib.rs`
- Test: `crates/zex-app/src/settings.rs` 内联测试

**Interfaces:**
- Produces:
  - `pub const SETTINGS_SCHEMA_VERSION: u32 = 1;`
  - `pub struct Settings { pub schema_version: u32, pub theme: ThemeSetting, pub language: LanguageSetting, pub default_view_mode: ViewMode, pub conflict: ConflictSetting, pub open_folder_after_extract: bool, pub default_encoding: EncodingSetting, pub double_click: DoubleClickSettings }`，`#[serde(rename_all = "camelCase", default)]`
  - **本任务同时定义双击的共享类型**，供 Task 4 使用：`pub enum DoubleClickAction { Open, ExtractHere, ExtractToFolder, Ask, None }`、`pub struct DoubleClickParams { pub destination: String, pub conflict: ConflictSetting, pub encoding: EncodingSetting, pub open_folder_after: bool }`、`pub struct DoubleClickSettings { pub default_action: DoubleClickAction, pub params: DoubleClickParams, pub overrides: BTreeMap<String, DoubleClickAction> }`；Task 4 只在 `double_click.rs` 实现解析函数。
  - `impl Default for Settings`
  - `pub fn load_settings(path: &Path) -> Settings`
  - `pub fn save_settings(path: &Path, settings: &Settings) -> std::io::Result<()>`
  - `pub fn settings_path() -> PathBuf`（`dirs::config_dir()/com.sutonzex.zexarch/settings.json`）
- 枚举值与前端一致：`system|light|dark`、`zh-CN|en`、`tree|browser`、`overwrite|skip`、`auto|utf-8|gbk|big5|shift-jis|cp437`。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn round_trips_settings_as_camel_case_json() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut settings = Settings::default();
    settings.language = LanguageSetting::ZhCn;
    save_settings(&path, &settings).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"schemaVersion\""));
    assert_eq!(load_settings(&path), settings);
}

#[test]
fn missing_or_broken_file_falls_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load_settings(&dir.path().join("nope.json")), Settings::default());
    let broken = dir.path().join("broken.json");
    std::fs::write(&broken, "{not json").unwrap();
    assert_eq!(load_settings(&broken), Settings::default());
}

#[test]
fn wrong_schema_version_falls_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(&path, r#"{"schemaVersion":2,"language":"en"}"#).unwrap();
    assert_eq!(load_settings(&path), Settings::default());
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app settings::tests`
Expected: FAIL

- [ ] **Step 3: 实现**

用 `serde` 反序列化到 `Settings`，`schemaVersion != 1` 返回默认；缺字段靠 `#[serde(default)]` 与 `Default`。`save_settings` 先写临时文件再 `rename`，并创建父目录。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app settings::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add crates/zex-app/src/settings.rs crates/zex-app/src/lib.rs crates/zex-app/Cargo.toml
git commit -m "feat(zex-app): persist settings as JSON"
```

---

### Task 4: 双击决策与目标模板

**Files:**
- Create: `crates/zex-app/src/double_click.rs`
- Modify: `crates/zex-app/src/lib.rs`
- Test: `crates/zex-app/src/double_click.rs` 内联测试

**Interfaces:**
- Produces:
  - `pub enum DoubleClickAction { Open, ExtractHere, ExtractToFolder, Ask, None }`（复用 Task 3 的定义）
  - `pub struct DoubleClickDecision { pub action: DoubleClickAction, pub dest: Option<PathBuf>, pub conflict: ConflictSetting, pub encoding: EncodingSetting, pub open_folder_after: bool }`
  - `pub fn resolve_double_click(settings: &DoubleClickSettings, archive: &Path, downloads: Option<&Path>) -> DoubleClickDecision`
  - `pub fn expand_destination(template: &str, archive: &Path, downloads: Option<&Path>) -> PathBuf`
  - `pub fn archive_extension_key(path: &Path) -> Option<String>`
  - `pub fn is_supported_archive(path: &Path) -> bool`
- 迁移来源：`apps/desktop/src/lib/doubleClick.ts` 的语义；支持的扩展名表以 `apps/desktop/src-tauri/src/startup.rs` 的 `ARCHIVE_EXTENSIONS` 为准，并在 Rust 中只保留一份。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn tar_gz_override_wins_over_gz() {
    let mut settings = DoubleClickSettings::default();
    settings.default_action = DoubleClickAction::ExtractHere;
    settings.overrides.insert("tar.gz".into(), DoubleClickAction::Open);
    let archive = Path::new(r"C:\a\b.tar.gz");
    assert_eq!(resolve_double_click(&settings, archive, None).action, DoubleClickAction::Open);
}

#[test]
fn expands_all_placeholders() {
    let out = expand_destination(
        r"{archive_dir}\out\{archive_stem}-{archive_name}",
        Path::new(r"C:\archives\sample.zip"),
        Some(Path::new(r"C:\Users\me\Downloads")),
    );
    assert_eq!(out, PathBuf::from(r"C:\archives\out\sample-sample.zip"));
}

#[test]
fn user_downloads_falls_back_to_archive_dir() {
    let out = expand_destination(r"{user_downloads}", Path::new(r"C:\archives\a.7z"), None);
    assert_eq!(out, PathBuf::from(r"C:\archives"));
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app double_click::tests`
Expected: FAIL

- [ ] **Step 3: 实现**

扩展名 key 取「最长匹配」（`tar.gz` 先于 `gz`）；`{archive_dir}`、`{archive_name}`、`{archive_stem}`、`{user_downloads}` 替换；`extract_here` 的 dest 为归档父目录；`extract_to_folder` 用模板；`extract_here` 忽略模板。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app double_click::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add crates/zex-app/src/double_click.rs crates/zex-app/src/lib.rs
git commit -m "feat(zex-app): resolve double-click actions"
```

---

### Task 5: egui 壳骨架、字体与主题

**Files:**
- Create: `apps/desktop-egui/Cargo.toml`
- Create: `apps/desktop-egui/src/main.rs`
- Create: `apps/desktop-egui/src/app.rs`
- Create: `apps/desktop-egui/src/fonts.rs`
- Create: `apps/desktop-egui/src/theme.rs`
- Modify: `Cargo.toml`（members 加入 `apps/desktop-egui`）
- Test: `apps/desktop-egui/src/fonts.rs` 内联测试、`app.rs` 的 kittest 冒烟

**Interfaces:**
- Produces:
  - `pub fn pick_font_path(candidates: &[PathBuf]) -> Option<PathBuf>`
  - `pub fn install_cjk_fonts(ctx: &egui::Context) -> bool`
  - `pub fn apply_theme(ctx: &egui::Context, theme: ThemeSetting)`（`system` → `ThemePreference::System`，`light`/`dark` → `ThemePreference::Light`/`Dark`）
  - `pub struct ZexApp`，实现 `eframe::App`
- `Cargo.toml`：`egui = "0.38"`、`eframe = { version = "0.38", default-features = false, features = ["glow", "default_fonts"] }`、`egui_extras = "0.38"`、`rfd = "0.15"`、`zex-app`、`serde`、`serde_json`。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn picks_the_first_existing_font() {
    let dir = tempfile::tempdir().unwrap();
    let existing = dir.path().join("msyh.ttc");
    std::fs::write(&existing, b"stub").unwrap();
    let picked = pick_font_path(&[dir.path().join("missing.ttf"), existing.clone()]);
    assert_eq!(picked, Some(existing));
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-arch-egui fonts::tests`
Expected: FAIL

- [ ] **Step 3: 实现**

`main.rs` 用 `eframe::run_native`，窗口 1100×720、最小 860×520、`with_decorations(false)`。`install_cjk_fonts` 读取 `msyh.ttc`（`FontData` 的 `index` 设为 0）并插入 `Proportional`/`Monospace` 首位。`apply_theme` 把 `ThemeSetting` 映射到 `egui::Theme`（system 用 `ctx.options_mut(|o| o.theme_preference = ThemePreference::System)`）。`ZexApp` 先渲染一个居中标题「方寸 / ZexArch」。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-arch-egui fonts::tests`
Expected: PASS
手工：`cargo run -p zex-arch-egui`，确认标题中文不是方块。

- [ ] **Step 5: 提交**

```bash
git add Cargo.toml apps/desktop-egui
git commit -m "feat(desktop-egui): bootstrap egui shell with CJK fonts"
```

---

### Task 6: 主界面（合并标题栏、树、虚拟化表格、状态栏）

**Files:**
- Create: `apps/desktop-egui/src/ui/mod.rs`
- Create: `apps/desktop-egui/src/ui/header.rs`
- Create: `apps/desktop-egui/src/ui/tree.rs`
- Create: `apps/desktop-egui/src/ui/file_table.rs`
- Create: `apps/desktop-egui/src/ui/status_bar.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Test: `tree.rs` 的纯函数测试、`file_table.rs` 的可见区间测试

**Interfaces:**
- Produces:
  - `pub fn build_tree(entries: &[Entry]) -> Vec<TreeNode>`，`TreeNode { name: String, path: String, depth: usize, is_dir: bool }`
  - `pub fn show_header(ui: &mut egui::Ui, state: &HeaderState) -> HeaderAction`
  - `pub fn show_file_table(ui: &mut egui::Ui, entries: &[Entry], selected: &mut Option<String>) -> Option<String>`
  - `pub fn visible_range(scroll_top: f32, row_height: f32, viewport_height: f32, len: usize) -> std::ops::Range<usize>`
  - `pub fn show_status_bar(ui: &mut egui::Ui, entries: &[Entry])`

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn builds_nested_tree_in_archive_order() {
    let entries = vec![dir("docs"), file("docs/a.txt"), file("readme.txt")];
    let tree = build_tree(&entries);
    assert_eq!(tree.iter().map(|n| n.depth).collect::<Vec<_>>(), vec![0, 1, 0]);
}

#[test]
fn visible_range_covers_only_viewport_rows() {
    assert_eq!(visible_range(0.0, 22.0, 220.0, 10_000), 0..11);
    assert_eq!(visible_range(220.0, 22.0, 220.0, 10_000), 10..21);
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-arch-egui ui::`
Expected: FAIL

- [ ] **Step 3: 实现**

顶部用 `egui::TopBottomPanel::top` 画合并行：品牌、打开/解压按钮、文件名、右侧窗口按钮（`ctx.send_viewport_cmd(ViewportCommand::Minimized(true))`、`ViewportCommand::Maximize(true)`、`ViewportCommand::Close`）。左侧 `SidePanel` 画 `CollapsingHeader` 树；中央用 `egui_extras::TableBuilder`，`body.rows(22.0, entries.len(), |mut row| ...)` 只构建可见行。底部 `TopBottomPanel::bottom` 画统计与偏好控件。无归档时用 `ui.centered_and_justified` 显示拖放提示。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-arch-egui ui::`
Expected: PASS
手工：用含中文文件名的 zip 打开，确认表格与树显示正常、滚动流畅。

- [ ] **Step 5: 提交**

```bash
git add apps/desktop-egui/src/ui apps/desktop-egui/src/app.rs
git commit -m "feat(desktop-egui): main archive browser layout"
```

---

### Task 7: 打开归档（对话框、拖放、命令行）

**Files:**
- Create: `apps/desktop-egui/src/jobs.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Test: `apps/desktop-egui/src/jobs.rs` 内联测试

**Interfaces:**
- Produces:
  - `pub enum Command { OpenDialog, OpenPath(PathBuf), CancelExtract }`
  - `pub enum Event { Opened(ArchiveListing), OpenFailed(ArchiveError), ExtractProgress(ExtractProgress), ExtractDone(ExtractReport), ExtractFailed(ArchiveError) }`
  - `pub fn first_archive_arg(args: impl Iterator<Item = String>) -> Option<PathBuf>`
  - `pub fn spawn_worker(rx: Receiver<Command>, tx: Sender<Event>, ctx: egui::Context) -> JoinHandle<()>`
- 拖放：`ctx.input(|i| i.raw.dropped_files.clone())`，取第一个 `is_supported_archive` 的路径。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn picks_first_supported_archive_argument() {
    let args = vec!["--flag".into(), r"C:\a\b.zip".into(), r"C:\c\d.7z".into()];
    assert_eq!(first_archive_arg(args.into_iter()), Some(PathBuf::from(r"C:\a\b.zip")));
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-arch-egui jobs::tests`
Expected: FAIL

- [ ] **Step 3: 实现**

后台线程 `spawn_worker` 循环 `rx.recv()`；`OpenDialog` 用 `rfd::FileDialog::new().add_filter(...).pick_file()`；`OpenPath` 调 `zex_app::list_archive`；成功后 `tx.send(Event::Opened(listing))` 并 `ctx.request_repaint()`。`ZexApp::new` 读取 `std::env::args().skip(1)`，有归档则发 `Command::OpenPath`。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-arch-egui jobs::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add apps/desktop-egui/src/jobs.rs apps/desktop-egui/src/app.rs
git commit -m "feat(desktop-egui): open archives from dialog, drop and argv"
```

---

### Task 8: 解压 UI（进度、取消、密码、冲突、编码）

**Files:**
- Create: `apps/desktop-egui/src/ui/progress.rs`
- Create: `apps/desktop-egui/src/ui/dialogs.rs`
- Modify: `apps/desktop-egui/src/app.rs`、`apps/desktop-egui/src/jobs.rs`
- Test: `apps/desktop-egui/src/ui/progress.rs` 的状态机测试

**Interfaces:**
- Produces:
  - `pub struct ExtractUiState { pub running: bool, pub entry: String, pub bytes: u64, pub total: Option<u64>, pub error: Option<ArchiveError>, pub password_prompt: Option<PasswordPrompt> }`
  - `impl ExtractUiState { pub fn apply(&mut self, event: &Event) }`
  - `pub fn show_progress(ui: &mut egui::Ui, state: &ExtractUiState) -> ProgressAction`
  - `pub fn show_password_prompt(ctx: &egui::Context, prompt: &mut PasswordPrompt) -> PasswordAction`
- 解压按钮：选目标目录（`rfd`）→ 发 `Command::Extract(ExtractRequest { ... })`；进度事件节流到 50ms。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn applies_progress_and_completion_events() {
    let mut state = ExtractUiState::default();
    state.apply(&Event::ExtractProgress(ExtractProgress::Bytes(128)));
    assert_eq!(state.bytes, 128);
    state.apply(&Event::ExtractDone(report()));
    assert!(!state.running);
    assert!(state.error.is_none());
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-arch-egui ui::progress::tests`
Expected: FAIL

- [ ] **Step 3: 实现**

`jobs.rs` 增加 `Command::Extract(ExtractRequest)`，调用 `zex_app::run_extract`，进度闭包发送 `Event::ExtractProgress`；取消按钮发 `Command::CancelExtract`（保存 `CancelToken` 克隆）。密码错误时 `Event::ExtractFailed`，UI 弹 `show_password_prompt`，确认后重发带密码的请求。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-arch-egui ui::progress::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add apps/desktop-egui/src/ui/progress.rs apps/desktop-egui/src/ui/dialogs.rs apps/desktop-egui/src/app.rs apps/desktop-egui/src/jobs.rs
git commit -m "feat(desktop-egui): extraction progress, cancel and password prompts"
```

---

### Task 9: 设置页

**Files:**
- Create: `apps/desktop-egui/src/ui/settings.rs`
- Create: `apps/desktop-egui/src/i18n.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Test: `i18n.rs` 键值测试、`settings.rs` 的变更持久化测试

**Interfaces:**
- Produces:
  - `pub enum Language { ZhCn, En }`
  - `pub fn t(language: Language, key: Key) -> &'static str`，`Key` 为枚举（Open、Extract、Settings、Theme…）
  - `pub fn show_settings(ui: &mut egui::Ui, settings: &mut Settings) -> SettingsAction`
  - `SettingsAction { Close, Changed }`
- 分区：外观、浏览、解压、双击、关于。每次变更立即 `save_settings`。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn translates_core_labels() {
    assert_eq!(t(Language::ZhCn, Key::Open), "打开");
    assert_eq!(t(Language::En, Key::Extract), "Extract to…");
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-arch-egui i18n::tests`
Expected: FAIL

- [ ] **Step 3: 实现**

`i18n.rs` 用 `match (language, key)` 返回静态字符串，覆盖现有前端 `zh-CN.json` / `en.json` 的键。`settings.rs` 用 `ComboBox`、`Checkbox`、`TextEdit` 编辑 `Settings`，`Changed` 时调用 `save_settings`。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-arch-egui i18n::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add apps/desktop-egui/src/i18n.rs apps/desktop-egui/src/ui/settings.rs apps/desktop-egui/src/app.rs
git commit -m "feat(desktop-egui): settings page with zh/en i18n"
```

---

### Task 10: 双击处理器与单实例

**Files:**
- Create: `crates/zex-app/src/single_instance.rs`
- Modify: `crates/zex-app/src/lib.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Test: `single_instance.rs` 内联测试、`app.rs` 的双击决策测试

**Interfaces:**
- Produces:
  - `pub fn acquire(name: &str, on_open: impl Fn(String) + Send + 'static) -> std::io::Result<Option<SingleInstance>>`，返回 `None` 表示已有实例
  - `pub fn forward(name: &str, path: &Path) -> std::io::Result<()>`
  - `pub fn archive_from_args(args: impl Iterator<Item = String>) -> Option<String>`（从 `startup.rs` 迁移）
- 实现：`CreateMutexW` 检查 `ERROR_ALREADY_EXISTS`；首实例起线程 `CreateNamedPipeW`/`ConnectNamedPipe` 读 UTF-8 路径；第二实例 `CreateFileW`/`WriteFile` 后退出。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn second_instance_forwards_a_chinese_path() {
    let name = format!("zex-test-{}", std::process::id());
    let (tx, rx) = std::sync::mpsc::channel();
    let first = acquire(&name, move |p| tx.send(p).unwrap()).unwrap();
    assert!(first.is_some());
    forward(&name, Path::new(r"C:\归档\示例.zip")).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), r"C:\归档\示例.zip");
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app single_instance::tests`
Expected: FAIL

- [ ] **Step 3: 实现**

在 `main.rs` 启动时先 `acquire`；`None` 则 `forward` 后 `std::process::exit(0)`。`ZexApp` 收到转发路径时按 `resolve_double_click` 执行（open / extract_here / extract_to_folder / ask / none），`ask` 用 `egui::Modal` 确认。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app single_instance::tests`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add crates/zex-app/src/single_instance.rs crates/zex-app/src/lib.rs apps/desktop-egui/src/app.rs
git commit -m "feat: double-click handler and single-instance forwarding"
```

---

### Task 11: 绿色版打包、验收与移除 Tauri 壳

**Files:**
- Modify: `Cargo.toml`（移除 `apps/desktop/src-tauri`）
- Delete: `apps/desktop/`（整目录）
- Modify: `README.md`、`THIRD-PARTY-NOTICES.md`（删除 Tauri 相关条目）
- Create: `target` 外的打包脚本（如 `scripts/package-green.ps1`）

**Interfaces:**
- 产物：`ZexArch.exe` + `README.txt` + 许可文件，zip 到 `target\green\ZexArch-0.1.0-win-x64.zip`。

- [ ] **Step 1: 全量门禁**

Run:
```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
Expected: 全部 0；测试数与迁移前基线对比只增不减。

- [ ] **Step 2: 手工验收清单**

- 打开 zip / 7z / rar / tar.gz，中文文件名正常。
- 拖入归档、命令行传入归档、第二次启动转发。
- 解压到目录、取消、密码错误重试、编码切换后列表与解压一致。
- 设置修改后重启保留；损坏 settings.json 后能启动。
- 双击处理器五种动作；「先询问」弹窗。
- 窗口最小化/最大化/关闭、8px 边缘缩放。

- [ ] **Step 3: 删除旧壳**

```bash
git rm -r apps/desktop
# 更新 Cargo.toml members、README、THIRD-PARTY-NOTICES
```

- [ ] **Step 4: 打包绿色版**

```bash
cargo build --release -p zex-arch-egui
# 复制 target/release/zex-arch-egui.exe -> ZexArch.exe
# 复制 LICENSE-MIT、LICENSE-APACHE、THIRD-PARTY-NOTICES.md、THIRD-PARTY-LICENSES.txt、THIRD-PARTY-NOTICES/unrar-rs-LICENSE.txt
# Compress-Archive 到 target/green/ZexArch-0.1.0-win-x64.zip
```

- [ ] **Step 5: 冒烟启动与提交**

```bash
target\green\ZexArch-0.1.0-win-x64\ZexArch.exe
# 确认进程存活、窗口出现、关闭返回 0
git add -A
git commit -m "feat: replace Tauri shell with egui and ship portable build"
```
