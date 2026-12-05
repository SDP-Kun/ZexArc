# ZexArch / 方寸

免费、开源、界面好看的桌面压缩工具。Windows 首发，核心引擎保持平台无关。

## 状态

当前为 **0.1.0 预发布**（Windows x64）。P0 / P1 已完成，P2 已覆盖压缩写入、原地编辑、拖出、资源管理器集成和多窗口。

- P0：打开 ZIP / TAR、浏览包内文件、解压到指定目录，实时进度、取消、覆盖 / 跳过冲突策略、中文文件名编码探测、浅色 / 深色 / 跟随系统主题与中英文切换。
- P1：压缩 TAR（`.tar.gz` / `.tar.bz2` / `.tar.xz` / `.tar.zst`）、单文件压缩（`.gz` / `.bz2` / `.xz` / `.zst`）、7z、只读 RAR / RAR5 与加密归档读取。
- P2：新建 ZIP / TAR.GZ / 7z、向当前归档追加、删除 / 重命名条目、拖出解压、资源管理器右键菜单、文件关联、独立询问窗与任务窗、多窗口。
- 安装包：绿色 zip 与按用户 MSI（不需要管理员）。

这是早期版本，格式覆盖面还很窄；完整路线图见[设计文档](docs/superpowers/specs/2026-12-02-zex-arc-design.md)。

## 特性

- **界面优先**：干净、克制、跟手的桌面体验，而不是把命令行工具套一层皮
- **大包不卡**：文件列表虚拟滚动；解压在 Rust 侧执行，进度通过事件实时回传
- **中文名不乱码**：优先读取 UTF-8 标志位，缺失时自动探测 GBK / Big5 / Shift-JIS / CP437，界面里也可手动指定文件名编码、随时换一个重试。手动指定对 ZIP / TAR / RAR 与压缩 TAR（`.tar.gz` 等）是按原始文件名字节重解码，选对编码就能真正修复乱码；7z 与单文件压缩（`.gz` / `.bz2` / `.xz` / `.zst`）没有原始名字节，只有尽力而为的重解，名字可能仍不对甚至被改坏——以列表实际显示为准，不对就换一种编码
- **路径安全**：拒绝 `..`、绝对路径和 Windows 保留名，避免解压穿越
- **双击即用**：双击压缩包按设置执行——打开列表 / 解压到当前文件夹 / 解压到独立文件夹 / 先询问。选「先询问」时会先弹独立小窗，让你直接选择打开列表、两种解压方式或取消；取消会退出本次实例且不保存选择。目标路径支持 `{archive_dir}`、`{archive_name}`、`{archive_stem}`、`{user_downloads}` 模板，也可按扩展名单独覆盖
- **多窗口**：双击或从右键菜单打开另一个压缩包会新开一个窗口，可并排查看/操作多个归档；不带文件参数启动时仍会聚焦已运行实例
- **压缩与追加**：工具栏「压缩」新建 ZIP / TAR.GZ / 7z；打开归档后「添加」或把文件拖进窗口即可追加，原条目保留，过程可取消
- **原地编辑**：打开 ZIP / 7z / TAR.GZ / TAR 后可删除或重命名条目；先写临时包再原子替换，失败或取消不会破坏原包；RAR 与加密归档只读
- **拖出即解压**：把条目拖到状态栏「解压到当前文件夹」区域，或直接拖到资源管理器/桌面；拖动多选时逐条处理
- **独立任务窗**：从资源管理器或双击发起的解压 / 压缩只开一个独立小任务窗，不占用主列表；解压成功 3 秒后自动关闭（鼠标悬停暂停），失败保留并可重试；主窗口里主动发起的任务仍使用浮层
- **可靠写入**：压缩、追加、编辑都先写临时包再原子替换，失败或取消不会破坏原文件
- **取消即停**：取消后清理未完成的输出，不留下半截文件
- **双主题、双语**：浅色 / 深色 / 跟随系统，中文 / English，切换即时生效
- **系统集成**：资源管理器右键菜单（打开 / 解压到当前或独立文件夹 / 压缩 / 添加到压缩包，支持多选）、文件关联（`OpenWithProgids`）、设置页开关；全部写在 HKCU，不需要管理员。Win11 顶层现代菜单通过可选的 MSIX sparse package 提供，签名接入 SignPath（审核中）
- **不联网、不收集遥测**

## 格式支持

| 格式 | 读取 | 写入 | 阶段 | 说明 |
|---|---|---|---|---|
| ZIP（`.zip`） | ✅ | ✅ | P2 | 常规与加密 ZIP（AES-256、ZipCrypto）；加密条目可列出、读取时提示输入密码 |
| TAR（`.tar`） | ✅ | 仅原地编辑 | P2 | 纯 TAR；可删除/重命名条目，不提供新建 |
| 压缩 TAR（`.tar.gz` / `.tar.bz2` / `.tar.xz` / `.tar.zst`） | ✅ | 仅 `.tar.gz` | P2 | 自动识别内层 TAR；创建与追加只写 `.tar.gz` |
| 单文件压缩（`.gz` / `.bz2` / `.xz` / `.zst`） | ✅ | — | P1 | 显示一个条目，解压为去掉压缩扩展名的原文件名 |
| 7z（`.7z`） | ✅ | ✅ | P2 | 内容加密可列出、读取时提示输入密码；头部加密（`-mhe`）需先输入密码才能列出条目 |
| RAR（RAR4 / RAR5，`.rar`） | 只读 | 永不支持 | P1 | 内容加密可列出、读取时提示输入密码；头部加密（`-hp`）需先输入密码才能列出条目；见下方「为什么 RAR 只能读」 |
| ISO、CAB、LZH、cpio、ar | 规划 | 部分规划 | P1.x– | 冷门只读格式按需启用 |

P0 与 P1 只做读取与解压；P2 起支持创建 ZIP / TAR.GZ / 7z、向当前归档追加，以及对 ZIP / 7z / TAR.GZ / TAR 删除或重命名条目。加密写入暂未提供，遇到加密归档会拒绝追加或编辑。

加密归档的边界：**内容加密**（加密 ZIP、7z 未启用 `-mhe`、RAR 未启用 `-hp`）的条目表可以正常列出，读取条目时提示输入密码；**头部加密**（7z `-mhe`、RAR `-hp`）的条目表本身也是密文，打开归档时即提示输入密码，输入正确密码后才能列出条目。密码错误会给出可重试的提示；密码只驻留内存用于解密，不持久化、不写日志。ZIP AE-1 / AE-2 与 RAR5 自带口令验证信号，能准确识别密码错误；ZipCrypto、7z 与 RAR4 没有，这类格式下「密码错误」与「密文损坏」无法区分——如果你确定密码正确，文件可能已损坏。

### 为什么 RAR 只能读、不能写

- RAR 的压缩算法是**闭源**的，没有公开规范。
- 唯一可用的实现来自 RARLAB 的 UnRAR 源码，其许可允许解压，但**明确禁止**用它开发 RAR 兼容的压缩器。
- 因此 ZexArch **只读取 RAR，永远不会创建 RAR 文件**；「压缩为 RAR」不会出现在界面里。

RAR 只读支持使用 [`unrar-rs`](https://crates.io/crates/unrar-rs)，采用 **Apache-2.0 + UnRAR 限制条款**。该限制要求不得用于开发 RAR 兼容压缩器；本项目只把它用于读取 / 解压，不包含任何 RAR 压缩代码。完整许可文本与归属见 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)。

RAR4 与 RAR5 都由 `unrar-rs` 引擎支持。仓库中的端到端夹具由 WinRAR 7.30 生成（该版本不接受 `-ma4`），只包含 RAR5；RAR4 目前只有引擎级测试间接覆盖。

## 构建

### 环境要求

- **Rust 1.100.1+**（stable；`unrar-rs 0.16.10` 的最低支持版本）
- Windows 10 1809+ / Windows 11
- Visual Studio Build Tools，勾选「使用 C++ 的桌面开发」（xz / zstd 等编解码库的 `-sys` 依赖需要 C 工具链，Linux 上使用发行版的 GCC / Clang）
- **不需要管理员权限**，也不需要 Node.js 或 WebView2

### 开发

```bash
cargo run -p zex-arch-egui
```

### 构建绿色版

```powershell
cargo build --release -p zex-arch-egui -p zex-shell-win
powershell -File scripts/package-green.ps1
```

产物是 `target\green\ZexArch-0.1.0-win-x64.zip`，包含主程序、右键菜单 DLL、README 与许可文件。

### 构建 MSI

需要先生成绿色版，然后：

```powershell
powershell -File scripts/package-msi.ps1
```

脚本在缺少 WiX 时会通过 `dotnet tool` 安装 WiX Toolset 5（需要 .NET SDK）。产物是 `target\green\ZexArch-0.1.0-x64.msi`，按用户安装到 `%LOCALAPPDATA%\Programs\ZexArch`，不需要管理员。

绿色版默认不写注册表；在设置 →「系统集成」开启右键菜单 / 文件关联后才会写入 HKCU。可用 `ZexArch.exe --uninstall-shell` 或设置页「取消全部集成」清理。

## 测试

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI 定义在 `.github/workflows/ci.yml`：

- `rust-windows`：格式检查、Clippy（警告即错误）、全工作区测试
- `msrv`：Windows 上安装 Rust 1.100.1，运行 `cargo +1.100.1 check --workspace`
- `rust-linux`：`cargo test -p zex-core -p zex-formats`，保证核心库不依赖 Windows

发布工作流见 `.github/workflows/release.yml`：构建绿色包和 MSI，按需调用 SignPath 签名。

## 仓库结构

- `crates/zex-core` — 平台无关的核心：领域类型、路径安全、编码探测、解压管线、取消与进度
- `crates/zex-formats` — 格式适配器（ZIP、TAR、tar.* 压缩链、gz/bz2/xz/zst、7z、只读 RAR）
- `crates/zex-app` — 无 UI 依赖的应用服务层：列表、解压任务、设置、双击决策、单实例
- `apps/desktop-egui` — egui / eframe 桌面壳
- `crates/zex-shell-win` — Windows 资源管理器右键菜单 COM 组件
- `packaging/msi` — WiX MSI 安装包定义
- `scripts/` — 绿色版 / MSI 打包与 Shell 安装脚本
- `tools/icon-gen` — SVG 到 PNG / ICO 的图标生成器
- `docs/` — 设计文档与实施计划

## 隐私

- 不收集遥测，不上传任何数据，不发起网络请求。
- 只读取用户主动打开或拖入的压缩包，只写入用户选择的目标目录。

## 许可

本项目以 **MIT OR Apache-2.0** 双许可发布，可任选其一。全文见 [LICENSE-MIT](LICENSE-MIT) 与 [LICENSE-APACHE](LICENSE-APACHE)。

第三方依赖的许可与归属见 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)，绿色版随附的完整许可证文本见 [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt)（由 `Cargo.lock` 生成）。其中 `unrar-rs` 的 **Apache-2.0 + UnRAR 限制条款**已在[上文](#为什么-rar-只能读不能写)说明：本项目仅读取 RAR，不实现 RAR 兼容压缩。
