# 系统右键集成设计

> 状态：待确认  
> 日期：2026-12-05  
> 范围：资源管理器右键菜单（传统 + Win11 顶层）、文件关联、设置页开关、CLI 与签名/打包。

## 1. 意图

让 ZexArch 从「打开应用再操作」变成资源管理器里顺手可用的工具：

- 右键一个压缩包：解压到当前文件夹、解压到独立文件夹、打开。
- 右键一个或多个文件/文件夹：用方寸压缩、添加到已有压缩包。
- 右键多个压缩包：批量解压。
- 双击 `.zip` / `.7z` / `.rar` 等默认用方寸打开（用户确认后）。
- 全部按用户注册（HKCU），不要求管理员；绿色版移动目录后能自动修复路径。
- Windows 11 顶层现代菜单通过可选的 MSIX sparse package 提供；传统菜单始终可用。

## 2. 范围

### 2.1 目标

- HKCU 注册传统右键菜单；不写 HKLM、不要求管理员。
- `IExplorerCommand` COM DLL（x64）支持单选、多选和动态菜单项。
- 文件关联：注册 ProgID、图标、`OpenWithProgids`、打开命令；不强行篡改用户默认应用。
- 设置页「系统集成」：右键菜单开关、文件关联开关、修复注册、打开默认应用设置。
- 绿色版启动时按当前 exe 路径自动修复已启用的注册项。
- CLI 子命令供 shell 调用：打开、解压到当前/独立文件夹、压缩、追加。
- Windows 11 顶层菜单：MSIX sparse package + 安装/卸载脚本；签名走 SignPath（待审核）。
- 卸载：删除本应用的注册表项、MSIX 包和 COM 注册，不影响其他应用。

### 2.2 非目标

- 不做 Windows 10/11 的「设为默认应用」强制修改；系统只允许用户确认。
- 不做托盘常驻、开机自启。
- 不注册目录背景菜单（`Directory\Background`）的所有功能；v1 只做文件/文件夹/归档三类对象。
- 不做缩略图预览、属性页扩展、拖放目标扩展。
- 不做 32 位 Explorer 支持（现代 Windows 只有 x64/ARM64；本项目先 x64）。
- 不为 Windows 11 顶层菜单购买/保管证书；SignPath 批准前不发布已签名的 MSIX。

### 2.3 反目标

- 覆盖或删除用户已有的文件关联/右键菜单。
- 未确认就把 `.zip` 等默认程序改成方寸。
- 注册表写入失败却假装成功。
- 绿色版移动后留下指向旧路径的菜单。
- 让 Explorer 加载一个无法卸载/更新的 DLL（必须支持版本化文件名与注销）。

## 3. 现状与约束

- 项目当前没有 shell 集成、CLI 子命令或注册表代码；`single_instance.rs` 只走 TCP，不写注册表。
- 现有 CLI 只识别 `--new-window <zip>` 和归档路径参数。
- 主窗口是 eframe/egui；所有耗时操作走 `jobs.rs` 的后台线程与事件。
- `zex-app` 已有 `list_archive`、`run_extract`、`run_create`、`Settings`，可直接复用。
- Windows 11 顶层菜单要求包身份（MSIX sparse package），传统 `HKCU\Software\Classes\*\shell` 动词只进「显示更多选项」。这是系统限制。
- Windows SDK（makeappx/signtool）当前不在 PATH；MSIX 构建脚本需支持从 NuGet `Microsoft.Windows.SDK.BuildTools` 取工具。
- 签名：已向 SignPath Foundation 提交申请，审核中；Phase 1 不依赖签名。

## 4. 方案

### 4.1 采用：COM `IExplorerCommand` + HKCU（Phase 1）

一个 x64 DLL 实现 `IExplorerCommand`：
- 单选/多选都通过 `IShellItemArray` 拿到全部路径。
- `EnumSubCommands` 动态返回适用命令；`GetState` 控制可见/禁用。
- `Invoke` 启动 `ZexArch.exe` 的 CLI 子命令。
- 注册在 `HKCU\Software\Classes\CLSID\{...}\InprocServer32`，通过 `ExplorerCommandHandler` 挂到文件/文件夹/归档的 verb 上。

优点：一套实现同时覆盖单选/多选、动态菜单、图标与本地化；不依赖安装包。  
代价：需要 Rust COM、x64 DLL、Explorer 重启/刷新、DLL 被占用时的更新策略。

### 4.2 备选：仅静态 HKCU 动词

最简单，无需 DLL；但只支持单选，无法多选，也无法动态隐藏菜单项。不满足「全部做」。

### 4.3 备选：外部 7z.exe / 第三方 shell 框架

引入额外二进制或第三方框架，破坏绿色单 exe 和无额外依赖目标。不采用。

### 4.4 Win11 顶层菜单：MSIX sparse package（Phase 2）

- 生成 per-user 的 MSIX sparse package，清单声明 `windows.fileExplorerContextMenus`，引用同一个 COM CLSID。
- 安装：`Add-AppxPackage -Path ZexArch.Shell.msix -ExternalLocation <绿色版目录>`；卸载：`Remove-AppxPackage`。
- 签名：SignPath Foundation 证书；本地开发用自签名证书 + `TrustedPeople`。
- 该包不复制 exe，只引用外部目录；因此绿色版目录仍可移动（移动后需重新注册外部位置）。

## 5. 详细设计

### 5.1 新 crate：`crates/zex-shell-win`

- `cdylib`，仅 Windows 编译；依赖 `windows`（COM/Shell）与 `zex-app`。
- 导出 `DllGetClassObject` / `DllCanUnloadNow` 与类工厂。
- 实现：
  - `IExplorerCommand`：`GetTitle`、`GetIcon`、`GetToolTip`、`GetCanonicalName`、`GetState`、`Invoke`、`EnumSubCommands`。
  - `IEnumExplorerCommand`：返回子命令。
  - 子命令类型：`Open`、`ExtractHere`、`ExtractToFolder`、`Compress`、`AddToArchive`。
- 选择判定：
  - 全部是受支持归档 → 显示解压命令；仅当恰好一个归档时显示「打开」。
- 全部是文件或文件夹（可混合）→ 显示压缩/追加命令。
- 混合归档与普通文件 → 只显示压缩/追加（把归档也当普通文件压缩）。
- 空选择 → 无命令。
- 路径去重、大小写不敏感；路径通过 `IShellItem::GetDisplayName(SIGDN_FILESYSPATH)` 获取。
- `Invoke` 只启动进程，不做解压/压缩；失败用 `MessageBoxW` 提示。
- 图标：`GetIcon` 返回 exe 图标；子命令可共用。

### 5.2 注册表布局（全部 HKCU）

```
HKCU\Software\Classes\CLSID\{GUID}\InprocServer32
    (Default) = <绿色版目录>\zex-shell-win.dll
    ThreadingModel = Apartment

HKCU\Software\Classes\*\shell\ZexArch
    MUIVerb = 方寸
    Icon = <exe>,0
    ExplorerCommandHandler = {GUID}

HKCU\Software\Classes\Directory\shell\ZexArch
    (同上)

HKCU\Software\Classes\SystemFileAssociations\.zip\shell\ZexArch
    (同上，针对归档扩展名，保证 Win10 也显示)

HKCU\Software\Classes\.zip
    OpenWithProgids\ZexArch.zip = (空)
HKCU\Software\Classes\ZexArch.zip
    (Default) = ZexArch Archive
    DefaultIcon = <exe>,0
    shell\open\command = "<exe>" "%1"
```

- `{GUID}` 固定写死，卸载时只删自己的 CLSID。
- 不写 `HKCU\Software\Classes\.zip` 的默认值，只加 `OpenWithProgids`，避免篡改用户现有默认程序。
- 归档扩展名：`.zip`、`.7z`、`.rar`、`.tar`、`.gz`、`.bz2`、`.xz`、`.zst`、`.tgz`、`.tbz2`、`.txz`。
- 注册/注销幂等；写入前先读旧值，失败回滚。
- 注册表操作放在 `zex-app::shell`，用 `winreg`（HKCU）封装；测试用可注入的根路径（`Software\ZexArchTest`）并在结束时删除。

### 5.3 CLI 与单实例

新增子命令（`main.rs` 解析）：

| 参数 | 行为 |
|---|---|
| `--shell-open <path>` | 用主窗口打开一个归档 |
| `--shell-extract-here <paths...>` | 批量解压到各自父目录 |
| `--shell-extract-to <paths...>` | 批量解压到各自 `<stem>\` |
| `--shell-compress <paths...>` | 打开压缩对话框，源预填，新建模式 |
| `--shell-append <paths...>` | 打开「选择目标压缩包」对话框，再进入追加模式 |
| `--new-window <path>` | 保持现状 |

- 单实例转发协议从「单行路径」升级为 JSON 行：
  ```json
  {"command":"shell-compress","paths":["C:\\a","C:\\b"]}
  ```
  旧格式（非 `{` 开头）仍按归档路径处理，避免升级后旧客户端失效。
- 第二实例把命令转发给首实例；首实例把命令放入**单一任务队列**，按顺序执行，并把主窗口置前。已有任务时排队，不并行、不覆盖 `CancelToken`。
- 若没有运行中的实例：启动一个「shell 任务」进程，显示主窗口与进度；全部成功且没有需要用户处理的失败/密码时自动关闭，否则保留窗口让用户处理。
- `--shell-extract-here` / `--shell-extract-to` 逐个解压；冲突策略固定 `Rename`（不静默覆盖），批量不自动打开文件夹；单个归档是否打开文件夹沿用设置。
- 批量中某个包失败或需要密码：暂停等待用户处理/取消，然后继续剩余；结束时汇总成功/失败。
- 多选压缩：打开压缩对话框并预填源，不直接创建；用户确认输出名和格式。
- 裸路径 `<archive>`（文件关联使用）沿用 `DoubleClickSettings`；`--shell-open <path>` 强制在主窗口打开列表。

### 5.4 设置页「系统集成」

新增 `Settings` 字段（`#[serde(default)]`）：
```rust
pub shell_context_menu: bool, // 默认 false
pub file_associations: bool,  // 默认 false
```
- 分区「系统集成」：
  - 开关「资源管理器右键菜单」
  - 开关「文件关联」
  - 状态行：已注册 / 未注册 / 路径已失效
  - 按钮「修复注册」「打开默认应用设置」「取消全部集成」
- 打开开关时立即注册并保存；关闭时注销并保存。
- 启动时若开关为真，重新写入当前 exe/dll 路径（修复绿色版移动）。
- 注册失败：回滚开关、显示错误，不静默。
- 文件关联只加 `OpenWithProgids`；「打开默认应用设置」用 `ms-settings:defaultapps?registeredAppUser=ZexArch`（不支持时退回 `ms-settings:defaultapps`）。
- 关闭文件关联前检测 `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\<ext>\UserChoice`：若默认程序是方寸，提示「移除后 Windows 会要求重新选择默认应用」，用户确认后再删 ProgID。
- `--uninstall-shell` 与设置页「取消全部集成」使用同一套清理逻辑，并删除 MSIX 包（如已安装）。

### 5.5 MSIX（Phase 2）

- `packaging/msix/AppxManifest.xml`：
  - Identity：`ZexArch.Shell`，Publisher 与证书一致，版本与产品版本一致。
  - `uap10:RuntimeBehavior="packagedClassicApp"`、`uap10:TrustLevel="mediumIL"`。
  - `desktop4:Extension Category="windows.fileExplorerContextMenus"`，引用 COM CLSID。
- 包形态：**manifest-only sparse package**。包内只放 `AppxManifest.xml` 与图标 assets，不复制 exe / DLL；`ExternalLocation` 指向绿色版目录。
- `scripts/package-msix.ps1`：
  - 从 NuGet `Microsoft.Windows.SDK.BuildTools` 取 `makeappx.exe` / `signtool.exe`（缓存到 `target/tools`）。
  - 暂存 manifest + assets；`makeappx pack`；可选 `signtool sign`。
- `scripts/install-shell.ps1` / `uninstall-shell.ps1`：
  - 安装：`Add-AppxPackage -Path <msix> -ExternalLocation <绿色版目录>`，再写传统菜单注册。
  - 卸载：`Remove-AppxPackage`，删除 HKCU 项，`SHChangeNotify`。
  - 绿色版移动后：设置页「修复注册」同时重写传统菜单并重新注册 MSIX 外部位置（先移除旧包，再按新路径安装）；启动自修复只做传统菜单，避免每次启动都动包管理器。
- 设置页开关同时管理传统菜单与 MSIX（若本机已安装/可安装）：关闭「右键菜单」时移除顶层包；「取消全部集成」移除包、文件关联和所有 HKCU 项。
- 独立清理：`ZexArch.exe --uninstall-shell` 与 `scripts/uninstall-shell.ps1`，即使绿色目录被直接删除也能清理 HKCU 注册。
- SignPath 审核通过后，在 GitHub Actions 中加签名 job：exe、DLL、MSIX。未通过前，MSIX 用自签名证书测试，不发布。

### 5.6 通知与刷新

- 注册/注销后调用 `SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, null, null)`，让 Explorer 立即刷新。
- DLL 更新：DLL 文件名带版本（`zex-shell-win-0.1.0.dll`）；注册新版本后删除旧文件（Explorer 可能锁住旧 DLL，失败则留待重启）。
- 卸载/升级时先注销 CLSID，再删文件。

### 5.7 错误处理

- 注册表写入失败：返回具体 key 与 Windows 错误码；UI 显示「注册失败：…」，开关回滚。
- COM 加载失败：Explorer 会静默不显示菜单；设置页提供「修复注册」与「重启资源管理器」提示。
- CLI 缺参数/路径不存在：`MessageBoxW` 或主窗口错误提示；不启动半截任务。
- 解压/压缩失败：复用现有错误提示与密码重试流程。

## 6. 测试计划

### 6.1 自动化

- `zex-app::shell` 单元测试：注册/注销/幂等/回滚；用 `HKCU\Software\ZexArchTest` 作为测试根，测试后删除。
- CLI 参数解析测试：所有子命令、多路径、空路径、旧格式兼容。
- 单实例 JSON 协议测试：序列化/反序列化、旧路径兼容。
- 文件关联选择：只加 `OpenWithProgids`，不覆盖默认值。

### 6.2 手工矩阵

1. 右键单个 zip：打开 / 解压到当前 / 解压到独立文件夹。
2. 右键多个 zip：批量解压；每个输出目录正确。
3. 右键多个文件/文件夹：压缩对话框预填；追加对话框可选目标包。
4. 右键混合选择：只出现压缩/追加。
5. 移动绿色版目录后重启：菜单仍可用（路径已修复）。
6. 设置页开关注册/注销；注销后菜单消失。
7. 文件关联：右键「打开方式」出现方寸；设为默认后双击打开。
8. Win11：安装 MSIX 后顶层菜单出现；卸载后消失。
9. 卸载/升级：旧 DLL 不残留，注册表无孤儿项。

## 7. 分阶段

- **Phase 1**：`zex-shell-win` COM DLL + HKCU 注册 + CLI + 设置页 + 文件关联。无需证书，可立即开发和测试。
- **Phase 2**：MSIX sparse package + SignPath 签名工作流。等 SignPath 审核通过后启用；本地用自签名证书验证。

## 9. 评审决议

1. **执行实例**：已运行的实例接收命令并放入单一任务队列，主窗口置前；不另起并行 shell 进程。无实例时启动 shell 任务进程，成功后自动关闭，失败/密码保留。
2. **裸路径入口**：`ZexArch.exe <archive>`（文件关联）沿用 `DoubleClickSettings`；`--shell-open` 强制打开列表。两者行为在首次启动与转发时一致。
3. **右键解压**：冲突固定 `Rename`，不静默覆盖；批量不自动打开文件夹（单个沿用设置）；失败或密码时暂停处理，继续剩余任务并汇总。
4. **卸载与默认应用**：关闭关联前检测 `UserChoice`，若默认是方寸则警告确认；`--uninstall-shell` 与 `scripts/uninstall-shell.ps1` 提供独立清理，删 HKCU 项与 MSIX 包。
5. **MSIX 形态**：manifest-only sparse package，二进制留在绿色目录；`ExternalLocation` 指向该目录。移动目录后「修复注册」重新注册外部位置；启动自修复只修传统菜单。设置页开关同时管理包与传统菜单。
6. **多选打开**：只有恰好一个归档时显示「打开」；多选只提供解压与压缩/追加。

## 8. 留给实现者的决定

- MSIX 清单的精确 `desktop4/desktop5` 元素与最低 Windows 版本，按微软文档校准。
- COM DLL 的版本化文件名策略与 Explorer 重启提示文案。
- `IExplorerCommand` 子命令的本地化方式（编译期中英字符串表）。
- 批量解压完成后的窗口关闭策略（成功即关、失败保留）。
- `SHChangeNotify` 的调用时机与 Explorer 刷新延迟。
