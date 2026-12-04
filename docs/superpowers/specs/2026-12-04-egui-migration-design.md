# 桌面壳从 Tauri 迁移到 egui

日期：2026-12-04
状态：已批准（egui 0.38）

## 意图

现有桌面壳是 Tauri 2 + React/TypeScript。用户认为太重：需要 WebView2、前端构建链和两套运行时。迁移到纯 Rust 的 egui 0.38 / eframe，保留 `zex-core` 与 `zex-formats` 的格式读取与解压引擎，最终产出单 exe 绿色版。

## 目标

1. 用 `eframe` + `egui_extras` 重建主窗口：合并标题栏、目录树、虚拟化文件表、状态栏。
2. 用 `crates/zex-app` 承载无 UI 依赖的应用服务层：打开/列表、解压任务、设置持久化、双击决策、路径模板。
3. 保留现有行为：双击处理器、单实例转发、编码覆盖、密码提示、冲突策略、进度与取消。
4. 设置文件从 `localStorage` 迁移到 `%APPDATA%\com.sutonzex.zexarch\settings.json`，`schemaVersion` 仍为 1。
5. 中文界面与中文文件名正常显示（加载系统 CJK 字体）。
6. 绿色版单 exe，无 WebView2 依赖。

## 非目标

- 本波不实现压缩写入、文件关联注册、右键菜单注册（后续批次）。
- 不实现多窗口，每个进程仍只有一个主窗口。
- 不迁移 WebView2 里的旧 `localStorage` 设置（一次性重置为默认值，可接受）。
- 不保证设置文件与旧前端逐字节相同，只保证字段语义兼容。

## 方案

新建两个 crate：

- `crates/zex-app`：纯 Rust 服务层，不依赖 egui/eframe。把 `apps/desktop/src-tauri/src/service.rs` 的列表/读取/编码逻辑迁入，并新增设置、双击决策、解压任务封装。可被单元测试直接覆盖。
- `apps/desktop-egui`：`eframe` 应用。UI 即时模式，后台任务通过 `std::sync::mpsc` 与 UI 通信，`ctx.request_repaint()` 唤醒。

旧 Tauri 壳 `apps/desktop` 在迁移期间保留，Task 11 验收通过后删除。

### 关键选择

- **表格**：`egui_extras::TableBuilder::body.rows(height, count, ...)` 只构建可见行，直接满足大归档。
- **右键菜单**：`Response::context_menu` 内置。
- **树**：`CollapsingHeader` + 扁平化节点模型；展开状态存 `HashSet<String>`。
- **字体**：启动时按顺序尝试 `C:\Windows\Fonts\msyh.ttc`（index 0）、`msyh.ttf`、`simhei.ttf`、`Deng.ttf`；读不到则继续用内置字体并在日志中告警。`egui::FontData` 的 `index` 字段处理 TTC。
- **文件对话框**：`rfd`（同步 API 放后台线程）。
- **单实例**：Windows 命名互斥量 `Local\com.sutonzex.zexarch`；第一个实例创建命名管道 `\\.\pipe\com.sutonzex.zexarch.open` 并监听，第二个实例把 UTF-8 路径写入管道后退出。使用 `windows-sys`。
- **设置**：`serde` + `serde_json`，字段 `camelCase`，读取时字段级回退。
- **测试**：纯逻辑用普通 `#[test]`；UI 只用少量 `egui_kittest` 冒烟，不追求快照全覆盖。

## 风险

- `egui` 每帧重排，超大归档必须依赖表格虚拟化；树节点折叠后不应展开全部子项。
- 中文字体在 TTC 集合中的 index 需要验证；失败时界面会显示方块，必须在 Task 5 用真实中文标题验证。
- 解压线程与 UI 共享状态需避免锁竞争；进度用原子计数 + 事件节流（每 50ms 一次）。
- 单实例管道在第二个实例崩溃时可能阻塞；写入使用超时。
- 旧 Tauri 壳删除前，两套设置存储并存，验收时以新壳的 JSON 为准。
