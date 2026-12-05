# 原地编辑、拖出与任务浮窗 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 补齐已打开归档的删除/重命名、条目拖出解压、以及紧凑任务浮窗与关闭确认。

**Architecture:** 原地编辑复用 `create_job` 的「解压到临时目录 → 重新规划 → 写新包 → 原子替换」管线；拖出分应用内 egui 拖拽与 Windows `DoDragDrop` 两层；任务浮窗保持单主窗口，改动 `progress.rs` 与 `app.rs` 的状态机。三个任务在独立 worktree 并行，主会话合并。

**Tech Stack:** Rust 1.100.1、egui/eframe 0.38、egui_extras 0.38、zex-core、zex-formats、zex-app、windows 0.62、windows-sys 0.61。

**Spec:** `docs/superpowers/specs/2026-12-06-edit-drag-taskwindow-design.md`

## Global Constraints

- 所有用户可见文案中英双语，新增 key 必须同时写 `zh` 与 `en`。
- 写操作必须「临时文件 + 原子替换」；失败或取消不能破坏原归档。
- 所有路径先规范化；拒绝 `..`、绝对路径、盘符、Windows 保留名。
- 不写注册表，不要求管理员。
- 每个任务结束跑 `cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- 测试使用 `tempfile`；测试结束清理临时目录。
- 不要重构无关模块；共享文件只做本任务需要的最小改动。

## Review Focus

1. 删除最后一个条目或重命名到自身子路径时，原包不能被清空或损坏；`run_edit` 必须返回错误并保持原文件哈希不变。
2. 重命名目标已存在（大小写不敏感）或包含 `..` / 反斜杠时，必须拒绝且不写盘。
3. 系统拖出取消、Explorer 复制失败或缓存目录被占用时，不留下用户可见的半成品；缓存清理失败不能阻塞退出。
4. 浮窗倒计时期间鼠标悬停必须暂停；悬停移出后从剩余时间继续，而不是重新计 3 秒。
5. shell 任务成功后的自动退出不能被「关闭确认」拦截；普通任务运行时关闭主窗口必须弹确认。

---

### Task 1: 原地编辑（删除 / 重命名）

**Files:**
- Create: `crates/zex-formats/src/write/tar_write.rs`
- Modify: `crates/zex-formats/src/write/mod.rs`
- Create: `crates/zex-app/src/edit_job.rs`
- Modify: `crates/zex-app/src/lib.rs`
- Modify: `crates/zex-app/src/create_job.rs`（`pub(crate)` 共享管线、`.tar` 识别）
- Modify: `apps/desktop-egui/src/jobs.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Modify: `apps/desktop-egui/src/ui/dialogs.rs`
- Modify: `apps/desktop-egui/src/ui/header.rs`
- Modify: `apps/desktop-egui/src/ui/compress_dialog.rs`（补 `OutputFormat::Tar` 的穷尽匹配）
- Modify: `apps/desktop-egui/src/i18n.rs`
- Test: 上述 crate 内联测试

**Interfaces:**
- Produces:
  - `zex_formats::write::OutputFormat::Tar`
  - `zex_app::edit_job::{EditOperation, EditRequest, EditReport, run_edit, validate_rename}`
  - `EditRequest { archive: PathBuf, format: OutputFormat, level: CompressionLevel, encoding: Option<String>, operation: EditOperation }`
  - `EditOperation::Delete { paths: Vec<String> } | Rename { from: String, to: String }`
  - `run_edit(request: &EditRequest, progress: &mut dyn FnMut(CreateProgress), cancel: &CancelToken) -> Result<EditReport, CreateError>`
  - `validate_rename(from: &str, to: &str) -> Result<String, String>`

- [ ] **Step 1: 写 TAR 写入失败测试**

在 `crates/zex-formats/src/write/mod.rs` 的测试模块加入：`create_writer(&path, OutputFormat::Tar, CompressionLevel::Normal)` 写一个目录与一个文件，`finish()` 后用 `crate::open_reader` 读回，断言两个条目（`zex-formats` 不能依赖 `zex-app`）。

- [ ] **Step 2: 运行并确认失败**

Run: `cargo test -p zex-formats write::tests::tar_writer_round_trips`
Expected: FAIL（`OutputFormat::Tar` 不存在）

- [ ] **Step 3: 实现 TAR 写入**

新增 `tar_write.rs`，实现 `ArchiveWriter`：`add_dir` 用 `tar::Builder::append_dir`，`add_file` 用 `Builder::append_data`（size 与 mtime 沿用 `tar_gz_write` 的写法），`finish` 调 `Builder::into_inner()` 后 `sync_all`。在 `write/mod.rs` 加 `Tar` 变体与 `create_writer` 分支。

- [ ] **Step 4: 写编辑安全测试**

在 `edit_job.rs` 测试：
- `validate_rename("dir/a.txt", "dir/b.txt") == Ok("dir/b.txt")`
- 拒绝 `""`、`"../x"`、`"/abs"`、`"dir\\a"`、`"dir/../a"`
- `validate_rename("dir", "dir/sub")` 拒绝（目录移入自身）
- ZIP 删除 `a.txt` 后新包只剩 `b.txt`，原包哈希改变但可重新打开
- ZIP 重命名 `a.txt` → `c.txt` 后条目正确
- 重命名到已存在条目返回错误且原包哈希不变
- 删除全部条目返回 `CreateError::NoEntries` 且原包哈希不变
- 加密 ZIP 返回 `CreateError::EncryptedAppend`
- 取消令牌预先取消返回 `CreateError::Cancelled`
- `.tar.gz`、`.7z`、`.tar` 各一个删除或重命名用例

- [ ] **Step 5: 实现 `edit_job`**

在 `create_job.rs` 把 `extract_old`、`plan_with_stats`、`write_archive`、`atomic_replace`、`temp_path`、`create_temp_dir`、`TempDirGuard` 改为 `pub(crate)`；`format_from_path` 增加 `.tar`。`run_edit` 流程：校验格式（RAR → `UnsupportedFormat`）→ `list_archive` → 拒绝加密条目 → 解压到临时目录 → 在临时目录应用删除/重命名（先校验路径必须位于临时目录内）→ `plan_with_stats` → 空计划返回 `NoEntries` → `write_archive` 到 `.zexport` → `atomic_replace`。任何错误都删除临时文件并保留原包。

- [ ] **Step 6: 接入 jobs 与 UI**

- `jobs.rs` 增加 `Command::Edit(EditRequest)`、`Event::EditProgress(CreateProgress)`、`Event::EditDone(EditReport)`、`Event::EditFailed(String)`；worker 调 `run_edit`。
- `app.rs` 增加 `rename_prompt: Option<RenamePrompt>`、`delete_confirm: Option<String>`；右键菜单与头部工具栏加「重命名」「删除」；事件完成后重新 `Command::OpenPath` 当前归档。
- `dialogs.rs` 增加 `RenamePrompt { from, to, error }` 与 `show_rename_prompt`、`show_delete_confirm`。
- `i18n.rs` 增加 `Rename`、`Delete`、`RenameTitle`、`DeleteConfirm`、`EditFailed`、`EditDone` 的中英文。

- [ ] **Step 7: 验证并提交**

Run: `cargo test -p zex-formats write::tests`, `cargo test -p zex-app edit_job`, `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
Expected: 全部 0
Commit: `feat(edit): delete and rename entries in open archives`

---

### Task 2: 拖出解压（应用内 + 系统级）

**Files:**
- Modify: `apps/desktop-egui/src/ui/file_table.rs`
- Modify: `apps/desktop-egui/src/ui/status_bar.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Create: `apps/desktop-egui/src/drag_out.rs`
- Modify: `apps/desktop-egui/src/main.rs`（`mod drag_out;`）
- Modify: `apps/desktop-egui/Cargo.toml`（Windows 依赖）
- Modify: `apps/desktop-egui/src/i18n.rs`
- Test: 纯函数内联测试

**Interfaces:**
- Produces:
  - `TableActivation::DragStarted(String)`（新增变体）
  - `StatusBarOutcome { drop_entries: Option<Vec<String>> }`
  - `drag_out::{DragRequest, drag_cache_dir, cleanup_drag_cache, dropfiles_bytes, start_system_drag}`
  - `DragRequest { archive: PathBuf, entries: Vec<String>, encoding: Option<String>, total_bytes: u64 }`
  - `start_system_drag(request: DragRequest) -> Result<(), String>`

- [ ] **Step 1: 应用内拖拽测试与实现**

- 给 `file_table.rs` 的行 response 调用 `response.dnd_set_drag_payload(entry.path.to_string())`；`response.drag_started()` 时返回 `TableActivation::DragStarted(path)`。
- `status_bar.rs` 增加一个「解压到当前文件夹」投放区，用 `ui.dnd_drop_zone` 包裹；释放时把 payload 放入 `StatusBarOutcome::drop_entries`。
- `app.rs` 收到投放后，对每个条目发送 `Command::Extract(ExtractRequest { archive: 当前归档, dest: 归档父目录, conflict: Rename, entries: Some(vec![entry]), password: None, encoding: 当前编码提示 })`。
- 测试：`drop_target_dir(archive) == archive.parent()`（纯函数）。

- [ ] **Step 2: 系统拖出纯函数测试**

在 `drag_out.rs` 测试：
- `dropfiles_bytes(&[r"C:\a\b.txt"])` 前 20 字节是 `DROPFILES` 结构，`pFiles == 20`，`fWide == 1`，路径以 UTF-16 + 双 NUL 结尾。
- `drag_cache_dir()` 位于 `%LOCALAPPDATA%\ZexArch\cache\drag`。
- `system_drag_allowed(2 * 1024 * 1024 * 1024 + 1) == false`，`system_drag_allowed(1024) == true`。

- [ ] **Step 3: 运行并确认失败**

Run: `cargo test -p zex-arch-egui drag_out::tests`
Expected: FAIL（模块不存在）

- [ ] **Step 4: 实现系统级 `DoDragDrop`**

在 `desktop-egui/Cargo.toml` 的 Windows 依赖加入 `windows = "0.62"`，features 至少包含 `Win32_Foundation`、`Win32_System_Com`、`Win32_System_Memory`、`Win32_System_Ole`、`Win32_UI_Shell`。实现：

- 自定义 `IDataObject`：`QueryGetData`/`GetData` 支持 `CF_HDROP`；首次 `GetData` 时把 `entries` 解压到 `drag_cache_dir()/<pid>-<nanos>`，返回 `DROPFILES` HGLOBAL。
- 自定义 `IDropSource`：`QueryContinueDrag` 返回 `DRAGDROP_S_DROP` / `DRAGDROP_S_CANCEL`，`GiveFeedback` 返回 `DRAGDROP_S_USEDEFAULTCURSORS`。
- `start_system_drag` 先检查总大小 ≤ 2 GB，再调用 `DoDragDrop(..., DROPEFFECT_COPY, ...)`；结束后 best-effort 删除缓存目录。
- `cleanup_drag_cache(max_age)` 在启动时删除 7 天前的目录。

- [ ] **Step 5: 接入拖拽离窗检测**

`app.rs` 记录 `dragging_entry: Option<String>`（来自 `DragStarted`）。每帧若 `dragging_entry` 仍在、指针按下且 `ctx.input(|i| i.pointer.hover_pos()).is_none()`，调用 `start_system_drag`；处理返回值并清空 `dragging_entry`。拖放期间 egui 线程会被 `DoDragDrop` 阻塞，这是预期行为。

- [ ] **Step 6: 验证并提交**

Run: `cargo test -p zex-arch-egui drag_out::tests`, `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
Expected: 全部 0
手工：拖一个条目到资源管理器，确认文件出现在目标目录；取消拖放后缓存目录可清理。
Commit: `feat(drag): extract entries by dragging out`

---

### Task 3: 任务浮窗与关闭确认

**Files:**
- Modify: `apps/desktop-egui/src/ui/progress.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Modify: `apps/desktop-egui/src/i18n.rs`
- Test: `progress.rs` 内联测试、`app.rs` 纯函数测试

**Interfaces:**
- Produces:
  - `ExtractUiState { ..., started_at: Option<Instant>, countdown: Option<f32>, hovered: bool }`
  - `ProgressAction::{Retry, OpenFolder, Close}`
  - `countdown_remaining(remaining: f32, hovered: bool, dt: f32) -> f32`（悬停返回原值；返回 `<= 0.0` 表示到期）
  - `should_confirm_close(running: bool, queue_len: usize) -> bool`
  - `append_error_log(path: &Path, message: &str) -> std::io::Result<()>`

- [ ] **Step 1: 写倒计时与关闭确认测试**

- `countdown_remaining(2.0, false, 0.5) == 1.5`
- `countdown_remaining(2.0, true, 0.5) == 2.0`（悬停暂停）
- `countdown_remaining(0.2, false, 0.5) <= 0.0`（到期）
- `should_confirm_close(true, 0) == true`、`should_confirm_close(false, 2) == true`、`should_confirm_close(false, 0) == false`
- `append_error_log` 写入含时间与消息的行；调用方只传错误类型与路径摘要，不传密码

- [ ] **Step 2: 运行并确认失败**

Run: `cargo test -p zex-arch-egui ui::progress::tests`
Expected: FAIL（函数不存在）

- [ ] **Step 3: 改浮窗布局与动作**

`show_progress(ctx, state, language)`：`Window` 固定 `[420.0, 260.0]`、`resizable(false)`、`collapsible(false)`；显示文件名、进度、速度（`bytes / elapsed`）、剩余大小；成功时显示「打开文件夹」与剩余秒数（每帧用 `countdown_remaining` 扣减，悬停时不变）；失败时显示错误摘要、「重试」「查看日志」「关闭」。返回值扩展 `Retry/OpenFolder/Close`。窗口 response 的 `hovered()` 写回 `state.hovered`。

- [ ] **Step 4: 接入 app 状态机**

- `Event::ExtractDone`：设置 `countdown = Some(3.0)`，仅当 shell 队列为空且无失败时启动倒计时；倒计时结束返回 `Close` 才设置 `close_after_shell`。
- `Event::ExtractFailed`：非密码错误记录 `last_extract_request`、写 `error.log`、`shell_keep_open = true`，保留浮窗。
- `ProgressAction::Retry`：重发 `last_extract_request`；`OpenFolder` 打开目标目录；`Close` 清理浮窗或退出。
- `update` 开头检测 `ctx.input(|i| i.viewport().close_requested())`：若有任务运行或队列非空且未确认，发 `ViewportCommand::CancelClose` 并显示确认窗；确认后 `ViewportCommand::Close`。`close_after_shell` 路径直接关闭，不弹确认。
- `i18n` 增加 `TaskExtractTitle`、`TaskCreateTitle`、`TaskRetry`、`TaskViewLog`、`TaskOpenFolder`、`TaskSecondsToClose`、`CloseWhileBusy`、`CloseAnyway`、`CloseCancel`。

- [ ] **Step 5: 验证并提交**

Run: `cargo test -p zex-arch-egui ui::progress`, `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
Expected: 全部 0
手工：shell 解压成功后 3 秒退出；悬停时暂停；运行中关闭主窗口弹确认。
Commit: `feat(ui): compact task window with retry and close guard`

---

### Task 4: 合并、全量验证与绿色包（主会话）

**Files:**
- Merge: 三个 worktree 分支
- Modify: 冲突文件（预计 `app.rs`、`i18n.rs`、`jobs.rs`）
- Modify: `scripts/package-green.ps1`（如需要）

- [ ] **Step 1: 合并三个分支**，逐个解决冲突；每合并一个跑 `cargo check`。
- [ ] **Step 2: 全量门禁**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- [ ] **Step 3: 手工冒烟**：删除/重命名 zip；应用内拖拽；系统拖出到资源管理器；浮窗倒计时与关闭确认。
- [ ] **Step 4: 重建绿色包**：`cargo build --release -p zex-arch-egui -p zex-shell-win`，`scripts/package-green.ps1`，从绿色目录 `--register-shell`。
- [ ] **Step 5: 提交并推送两个远端**。
