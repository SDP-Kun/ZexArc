# 系统右键集成 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让 ZexArch 接入资源管理器右键菜单、文件关联和 Win11 顶层菜单，并提供设置页开关与签名/打包工作流。

**Architecture:** `zex-app` 新增 `shell` 模块负责 HKCU 注册、菜单决策与 CLI 命令模型；`zex-shell-win` 是 x64 COM DLL，实现 `IExplorerCommand` 并启动主程序 CLI；`desktop-egui` 增加 shell 参数解析、单实例 JSON 转发、任务队列与设置页；Phase 2 用 manifest-only MSIX sparse package + SignPath 签名。

**Tech Stack:** Rust 2021、`windows` 0.62（COM/Shell）、`winreg` 0.56（HKCU）、eframe/egui 0.38、PowerShell、MSIX、GitHub Actions、SignPath。

**Spec:** `docs/superpowers/specs/2026-12-05-shell-integration-design.md`

## Global Constraints

- 只写 `HKCU`，绝不写 `HKLM`；不要求管理员。
- 固定 CLSID/ProgID；注销只删本应用的键，不碰其他应用。
- 文件关联只加 `OpenWithProgids`，不直接改 `.ext` 默认值；关闭前检测 `UserChoice`。
- 裸路径 `ZexArch.exe <archive>` 沿用 `DoubleClickSettings`；`--shell-open` 强制打开列表。
- shell 命令进入单一任务队列；不并行、不覆盖取消令牌。
- 右键解压冲突固定 `Rename`；批量不自动打开文件夹。
- 多选只有恰好一个归档时显示「打开」。
- COM DLL 为 x64、`ThreadingModel=Apartment`；DLL 文件名带版本。
- MSIX 为 manifest-only sparse package，二进制留在绿色目录。
- 新 UI 文案中英双语。
- 注册/注销后调用 `SHChangeNotify(SHCNE_ASSOCCHANGED)`。

## Review Focus

1. 注册表部分失败必须回滚，注销必须幂等；测试后不留下 HKCU 垃圾。
2. 文件关联不能覆盖用户现有默认程序；`UserChoice` 检测与警告。
3. shell 命令在已有任务运行时必须排队，不能覆盖 CancelToken。
4. 多选混合类型（归档 + 普通文件/文件夹）菜单项必须正确。
5. 绿色目录移动后，传统菜单与 MSIX 外部位置都能修复；DLL 被 Explorer 占用时的升级策略。

---

## Task 1: 设置字段与 HKCU 注册模块

**Files:**
- Modify: `crates/zex-app/src/settings.rs`
- Create: `crates/zex-app/src/shell.rs`
- Modify: `crates/zex-app/src/lib.rs`
- Modify: `crates/zex-app/Cargo.toml`（`winreg` 仅 Windows）
- Test: `crates/zex-app/src/shell.rs`（`#[cfg(test)]`）

**Interfaces:**
- Produces:
  ```rust
  pub const SHELL_CLSID: &str = "{...}";
  pub struct ShellPaths { pub exe: PathBuf, pub dll: PathBuf }
  pub fn register_context_menu(paths: &ShellPaths) -> Result<(), String>;
  pub fn unregister_context_menu() -> Result<(), String>;
  pub fn register_file_associations(paths: &ShellPaths) -> Result<(), String>;
  pub fn unregister_file_associations() -> Result<(), String>;
  pub fn associations_registered() -> bool;
  pub fn is_progid_default(extension: &str) -> bool;
  ```
  Test-only root parameter:
  ```rust
  fn register_context_menu_at(root: &str, paths: &ShellPaths) -> Result<(), String>;
  ```

- [ ] **Step 1: 给 Settings 加两个字段和归一化**

```rust
pub shell_context_menu: bool,
pub file_associations: bool,
```
Default 均为 `false`；`normalize` 读取 `shellContextMenu` / `fileAssociations`。

- [ ] **Step 2: 写失败的注册测试**

在 `shell.rs` 的测试模块中：
```rust
#[test]
fn registers_and_unregisters_context_menu_idempotently() {
    let root = r"Software\ZexArchTest\ContextMenu";
    let paths = ShellPaths { exe: PathBuf::from(r"C:\Apps\ZexArch.exe"), dll: PathBuf::from(r"C:\Apps\zex-shell-win-0.1.0.dll") };
    register_context_menu_at(root, &paths).unwrap();
    register_context_menu_at(root, &paths).unwrap();
    assert!(read_value(root, r"CLSID\{GUID}\InprocServer32", "").is_some());
    unregister_context_menu_at(root).unwrap();
    assert!(read_value(root, r"CLSID\{GUID}\InprocServer32", "").is_none());
    unregister_context_menu_at(root).unwrap();
}
```

- [ ] **Step 3: 跑测试确认失败**

Run: `cargo test -p zex-app shell::tests::registers_and_unregisters --offline`
Expected: FAIL，模块/函数不存在。

- [ ] **Step 4: 实现 HKCU 封装**

- `winreg::RegKey::predef(HKEY_CURRENT_USER)`，所有路径以 `Software\Classes` 为基。
- 写入 CLSID、`*\shell\ZexArch`、`Directory\shell\ZexArch`、归档扩展名的 `SystemFileAssociations`。
- 文件关联：`OpenWithProgids\ZexArch.zip`（空值）与 `ZexArch.zip\shell\open\command`。
- `unregister_*` 只删本应用 GUID/ProgID/verb。
- 测试用 `Software\ZexArchTest` 根，结束删除。
- 非 Windows 返回 `Err("shell integration is only supported on Windows")`。

- [ ] **Step 5: 跑测试确认通过**

Run: `cargo test -p zex-app shell --offline`
Expected: PASS；`cargo clippy -p zex-app --all-targets -- -D warnings` 通过。

- [ ] **Step 6: 提交**

```bash
git add crates/zex-app/src/settings.rs crates/zex-app/src/shell.rs crates/zex-app/src/lib.rs crates/zex-app/Cargo.toml
git commit -m "feat(app): add shell registration and integration settings"
```

---

## Task 2: 菜单决策、CLI 命令与单实例协议

**Files:**
- Modify: `crates/zex-app/src/shell.rs`
- Modify: `crates/zex-app/src/single_instance.rs`
- Modify: `apps/desktop-egui/src/main.rs`
- Test: `crates/zex-app/src/shell.rs`、`crates/zex-app/src/single_instance.rs`

**Interfaces:**
- Produces:
  ```rust
  pub enum ShellCommand { Open(PathBuf), ExtractHere(Vec<PathBuf>), ExtractTo(Vec<PathBuf>), Compress(Vec<PathBuf>), Append(Vec<PathBuf>) }
  pub enum ShellMenuCommand { Open, ExtractHere, ExtractTo, Compress, Append }
  pub fn menu_commands(items: &[PathBuf]) -> Vec<ShellMenuCommand>;
  pub fn parse_shell_args(args: &[String]) -> Result<Option<ShellCommand>, String>;
  pub fn encode_forward(command: &ShellCommand) -> String; // JSON line
  pub fn decode_forward(raw: &str) -> Option<ShellCommand>; // 旧路径兼容
  ```

- [ ] **Step 1: 写失败的菜单/解析测试**

```rust
#[test]
fn menu_for_mixed_selection_only_offers_compress() {
    let items = [PathBuf::from("a.zip"), PathBuf::from("b.txt")];
    assert_eq!(menu_commands(&items), vec![ShellMenuCommand::Compress, ShellMenuCommand::Append]);
}

#[test]
fn menu_for_multiple_archives_hides_open() {
    let items = [PathBuf::from("a.zip"), PathBuf::from("b.7z")];
    assert_eq!(menu_commands(&items), vec![ShellMenuCommand::ExtractHere, ShellMenuCommand::ExtractTo, ShellMenuCommand::Compress, ShellMenuCommand::Append]);
}

#[test]
fn parses_shell_extract_here_paths() {
    let args = vec!["--shell-extract-here".into(), "a.zip".into(), "b.rar".into()];
    assert_eq!(parse_shell_args(&args).unwrap(), Some(ShellCommand::ExtractHere(vec![...])));
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test -p zex-app --offline shell::tests::menu_for`
Expected: FAIL。

- [ ] **Step 3: 实现**

- `menu_commands` 按设计 5.1。
- `parse_shell_args` 支持 5 个子命令与裸路径；裸路径返回 `None`（交给现有双击逻辑）。
- 单实例转发：JSON 行 `{"command":"shell-extract-here","paths":[...]}`；`decode_forward` 对非 `{` 开头按旧路径处理。
- `main.rs` 解析 shell 参数，传给 `ZexApp::new`；首实例接收后入队。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p zex-app --offline shell single_instance`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git commit -am "feat(app): add shell command model and forwarding"
```

---

## Task 3: COM DLL `zex-shell-win`

**Files:**
- Create: `crates/zex-shell-win/Cargo.toml`
- Create: `crates/zex-shell-win/src/lib.rs`
- Modify: `Cargo.toml`（workspace member）
- Modify: `apps/desktop-egui/Cargo.toml`? 不需要
- Test: 纯逻辑复用 Task 2；COM 手工验证

**Interfaces:**
- 导出：`DllGetClassObject`、`DllCanUnloadNow`、`DllRegisterServer` 可选。
- `IExplorerCommand` 的 `Invoke` 调 `ZexArch.exe` CLI；路径从 `IShellItemArray` 读取。

- [ ] **Step 1: 创建 cdylib 骨架并编译**

`windows` 0.62 features：`Win32_Foundation`、`Win32_System_Com`、`Win32_UI_Shell`、`Win32_UI_WindowsAndMessaging`。
Run: `cargo check -p zex-shell-win --offline`
Expected: 编译通过（空导出）。

- [ ] **Step 2: 实现类工厂和 `IExplorerCommand`**

- `GetTitle/GetIcon/GetToolTip/GetCanonicalName/GetState/Invoke/EnumSubCommands`。
- `Invoke` 用 `ShellExecuteW` 启动 exe；参数按子命令拼接（路径加引号）。
- 选择项通过 `IShellItemArray::GetCount/GetItemAt` + `SIGDN_FILESYSPATH`。
- 只实现根命令 + 5 个子命令；根据 `menu_commands` 决定 `EnumSubCommands` 返回项。

- [ ] **Step 3: 编译并复制到绿色目录**

Run: `cargo build --release -p zex-shell-win --offline`
Expected: `target/release/zex_shell_win.dll`。

- [ ] **Step 4: 提交**

```bash
git add crates/zex-shell-win Cargo.toml
git commit -m "feat(shell): add Explorer command COM server"
```

---

## Task 4: App 任务队列与 shell 行为

**Files:**
- Modify: `apps/desktop-egui/src/app.rs`
- Modify: `apps/desktop-egui/src/jobs.rs`
- Modify: `apps/desktop-egui/src/main.rs`
- Test: `apps/desktop-egui/src/app.rs`（纯逻辑）

**Interfaces:**
- `ZexApp` 新增 `shell_queue: VecDeque<ShellCommand>`、`shell_launched: bool`。
- `drain_events` 中任务完成后取下一个。
- 打开对话框预填：`CompressState::new/append`。

- [ ] **Step 1: 写队列顺序测试**

```rust
#[test]
fn shell_queue_runs_in_order() {
    let mut q = VecDeque::from(vec![ShellCommand::ExtractHere(vec![PathBuf::from("a.zip")]), ShellCommand::ExtractHere(vec![PathBuf::from("b.zip")])]);
    assert_eq!(q.pop_front().unwrap(), ShellCommand::ExtractHere(vec![PathBuf::from("a.zip")]));
    assert_eq!(q.len(), 1);
}
```
（若直接复用 `VecDeque` 无逻辑，改为测试 `next_shell_command` 辅助函数。）

- [ ] **Step 2: 实现**

- 启动时若有 shell 命令，`shell_launched = true`，入队。
- `start_next_shell`：取出命令；Open → 打开归档；ExtractHere/To → 构造 `ExtractRequest`（`ConflictPolicy::Rename`，批量不自动开文件夹）；Compress/Append → 预填对话框。
- 任务完成事件后继续；全部成功且 `shell_launched` 且无用户窗口 → `ViewportCommand::Close`。
- 失败/密码 → 停止队列，保留窗口。
- 已有任务时 shell 命令入队，不并行。

- [ ] **Step 3: 编译与手工验证**

Run: `cargo build -p zex-arch-egui --offline`
手工：模拟 `ZexArch.exe --shell-extract-here test.zip`。

- [ ] **Step 4: 提交**

```bash
git commit -am "feat(ui): run shell commands in a single queue"
```

---

## Task 5: 设置页「系统集成」

**Files:**
- Modify: `apps/desktop-egui/src/ui/settings.rs`
- Modify: `apps/desktop-egui/src/i18n.rs`
- Modify: `apps/desktop-egui/src/app.rs`
- Test: `apps/desktop-egui/src/ui/settings.rs`（纯函数）

**Interfaces:**
- 设置分区：右键菜单开关、文件关联开关、状态、修复、打开默认应用设置。
- 注册路径：`current_exe()` 与同目录 `zex-shell-win-<version>.dll`。

- [ ] **Step 1: 加 i18n 键**

`ShellIntegration`、`ContextMenu`、`FileAssociations`、`Registered`、`NotRegistered`、`RepairRegistration`、`OpenDefaultApps`、`ShellRegisterFailed`、`ShellUnavailable`。

- [ ] **Step 2: 实现开关**

- 开启：调 `register_context_menu`；失败回滚并显示错误。
- 关闭：若 `is_progid_default` 为真先弹确认；再 `unregister_*`。
- 保存设置并刷新。
- 「修复注册」重写当前路径；「打开默认应用设置」用 `open_url`。

- [ ] **Step 3: 编译与手工验证**

Run: `cargo test -p zex-arch-egui`；手工开关注册/注销。

- [ ] **Step 4: 提交**

```bash
git commit -am "feat(ui): add system integration settings"
```

---

## Task 6: 打包、MSIX 与签名工作流（Phase 2）

**Files:**
- Modify: `scripts/package-green.ps1`
- Create: `packaging/msix/AppxManifest.xml`
- Create: `packaging/msix/Assets/*`
- Create: `scripts/package-msix.ps1`
- Create: `scripts/install-shell.ps1`
- Create: `scripts/uninstall-shell.ps1`
- Create: `.github/workflows/sign.yml`（或并入 release）

**Interfaces:**
- 绿色包复制 `zex-shell-win-<version>.dll`。
- MSIX manifest-only；`Add-AppxPackage -ExternalLocation`。
- SignPath action 签名 exe/dll/msix。

- [ ] **Step 1: 打包脚本复制 DLL**

`package-green.ps1` 增加 DLL 复制与版本化命名；运行成功。

- [ ] **Step 2: MSIX 清单与构建脚本**

`package-msix.ps1` 从 NuGet 取 BuildTools，`makeappx pack`；无证书时只生成未签名包并提示。

- [ ] **Step 3: 安装/卸载脚本**

`install-shell.ps1` 注册包 + `--register-shell`；`uninstall-shell.ps1` 调 `ZexArch.exe --uninstall-shell` + `Remove-AppxPackage`。

- [ ] **Step 4: SignPath 工作流**

GitHub Actions secrets：`SIGNPATH_API_TOKEN`、`SIGNPATH_ORGANIZATION_ID`、`SIGNPATH_PROJECT_SLUG`、`SIGNPATH_POLICY_SLUG`；无 secrets 时跳过签名。

- [ ] **Step 5: 提交**

```bash
git add scripts packaging .github
git commit -m "build: package and sign shell integration"
```

---

## Task 7: 全量验证

- [ ] **Step 1**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- [ ] **Step 2**：手工矩阵：单个/多个归档、多个文件/文件夹、混合选择、移动目录修复、开关注册/注销、文件关联、MSIX 安装/卸载。
- [ ] **Step 3**：重打绿色版；启动验证；提交修复。
