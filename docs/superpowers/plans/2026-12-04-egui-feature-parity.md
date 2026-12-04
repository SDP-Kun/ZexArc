# egui 功能补全 Implementation Plan

> **For agentic workers:** 按任务顺序实现；每完成一批跑 `cargo fmt`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`，最后重打绿色版。

**Goal:** 补齐 egui 壳相对旧 React UI 缺失的桌面功能，并修复列宽、单实例启动与归档内条目双击。

**Scope（已确认）**
- 表格列宽可拖动。
- 资源管理器双击 `ZexArch.exe` 时，已有实例要置前；归档内双击 `.exe` 要弹运行确认。
- 压缩包内的压缩包：解压到缓存后，用新窗口（新进程 `--new-window`）打开。
- 其余按旧 React UI 补齐：普通文件双击打开、exe 确认、右键菜单、面包屑、状态栏编码切换、打开/解压密码重试、解压设置（冲突/编码/解压后打开文件夹）生效、「先询问」对话框完整参数。

**Design decisions**
- 临时打开目录放在 `%LOCALAPPDATA%\ZexArch\cache\open\<pid>-<timestamp>`，启动时清理 7 天前的目录；不写注册表。
- 嵌套归档用新进程：`ZexArch.exe --new-window <临时文件>`；`--new-window` 跳过单实例端口。
- 单实例第二进程无归档参数时发送 `\x01` 哨兵，首实例收到后 `ViewportCommand::Focus`。
- 条目打开复用 `zex_app::run_extract`（单条目、Rename/Overwrite），避免另外维护一套读取管线。
- 打开文件用 Windows `ShellExecuteW`；非 Windows 回退 `xdg-open`。
- 列宽只做会话内拖动（egui_extras 自带状态），不做持久化。

---

## Task 1: zex-app 条目打开与单实例置前

- [ ] `is_executable_entry(path)`：移植旧 `openEntry.ts` 扩展名表，含大小写、末尾空格/点处理与测试。
- [ ] `extract_entry_to(archive, entry, dest, conflict, password, encoding) -> PathBuf`：调用 `run_extract`，用 `report.renamed` 修正 Rename 后的落盘路径。
- [ ] `open_cache_dir()` + `unique_open_dir()`：创建唯一缓存目录；`cleanup_open_cache()` 删除 7 天前目录。
- [ ] `forward_show()` / `SHOW_SENTINEL`，与路径转发共用监听线程；测试空参数转发。
- [ ] 测试：exe 扩展名判定、单条目解压路径、Rename 路径、置前哨兵。

## Task 2: jobs 与平台打开

- [ ] `Command::OpenEntry { request: EntryOpenRequest }`；`EntryOpenRequest { archive, entry, mode, password, encoding }`，`mode = Temp | Folder(PathBuf) | NewWindow`。
- [ ] `Command::ExtractDialog` 增加 conflict/encoding/open_folder_after，删除硬编码 Overwrite。
- [ ] `Command::OpenPath` 改成 `OpenRequest { path, password, encoding }`；失败事件带回请求，供密码重试。
- [ ] `open_in_shell(path)`：Windows `ShellExecuteW`，失败返回错误文案；`spawn_new_window(path)` 用当前 exe + `--new-window`。
- [ ] 事件：`EntryOpened { path }`、`EntryOpenFailed { request, kind }`、`OpenFailed { request, kind }`。
- [ ] 测试：参数解析、entry 请求路径、错误映射。

## Task 3: 主界面状态与导航

- [ ] 打开归档时应用 `default_encoding`；记住 `open_request` 以便密码重试。
- [ ] `open_password: Option<OpenPasswordPrompt>`：打开归档密码错误时提示，提交后带密码+编码重试。
- [ ] `entry_open: EntryOpenState`：普通文件直接 Temp；exe 弹确认；嵌套归档 NewWindow。
- [ ] `entry_password: Option<EntryPasswordPrompt>`：条目打开密码错误时重试。
- [ ] 解压开始/密码重试/完成后按 `open_folder_after` 打开目标目录；取消/失败清理。
- [ ] 面包屑：归档名 + 当前路径段，点击跳转。
- [ ] 状态栏编码菜单：选择后以该编码重开当前归档。
- [ ] 右键菜单：文件「打开」「解压到…」；目录「解压到…」。
- [ ] 「先询问」对话框增加冲突、编码、解压后打开文件夹。
- [ ] 设置页补齐双击参数冲突/编码/解压后打开文件夹。

## Task 4: 表格与对话框 UI

- [ ] `TableBuilder::resizable(true)`；确认名称列仍自动补满、拖动把手可见。
- [ ] `file_table` 返回右键菜单动作（行 + 屏幕坐标），或把上下文菜单状态交给 app。
- [ ] `ui/breadcrumbs.rs` 新组件。
- [ ] `ui/dialogs.rs` 新增 `show_open_executable`、`show_open_password`；升级 `show_ask_prompt`。
- [ ] 状态栏编码控件改为可点菜单。

## Task 5: 启动与验收

- [ ] `main.rs` 解析 `--new-window`：跳过 `acquire`，直接开窗；无归档参数的第二实例发送置前哨兵。
- [ ] `cargo fmt` / clippy / 全量测试。
- [ ] 重打绿色版，重启并让用户验证：列宽拖动、双击 exe、嵌套归档新窗口、面包屑、右键、编码、密码、解压设置。
