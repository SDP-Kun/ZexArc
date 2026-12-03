# ZexArch 设计文档

> 状态：已批准（2026-12-02）
> 日期：2026-12-02
> 公司：sutonzex（数通智科）
> 产品：ZexArch / 方寸
> 包标识：`com.sutonzex.zexarch`
> 仓库目录：`zex-arc`

---

## 1. 意图

做一个**免费、开源、界面好看的桌面压缩工具**，中文名「方寸」，英文名 ZexArch。Windows 首发，逐步覆盖 macOS / Linux，远期接入 HarmonyOS 与自研压缩格式。

真正的动机不是「市场上没有压缩功能」，而是：好用的（Bandizip、WinRAR）要收费或有广告，免费的（7-Zip）功能完整但界面停留在二十年前。所以要做的产品，**核心竞争力是"好看 + 顺手"**，而不是格式数量。

判断成功的标准：

- 我自己日常默认用它，不再打开 Bandizip / WinRAR
- 别人看到截图会问「这是什么软件」
- 双击一个压缩包时的行为，可以完全按我的习惯设定

## 2. 目标与非目标

### 目标（v1）

1. 双形态：独立主窗口 + 系统外壳集成（右键菜单、拖拽、文件关联）
2. 双击行为可配置，每个动作都能带默认参数
3. 主流格式的读写/只读覆盖，见 §6
4. 浅色 / 深色双主题，跟随系统，也支持手动固定
5. 中英双语，且架构上允许无限加语言
6. 中文文件名编码问题开箱即用
7. v1 只发布 Windows；核心代码保持平台无关，macOS / Linux 在 1.x 补齐

### 非目标（v1 明确不做）

- 云盘 / 在线分享 / 账号体系
- 增量备份、版本管理
- 手机端
- 自研压缩格式（只预留扩展点）
- HarmonyOS 客户端（只保证核心引擎可复用）
- 插件系统、脚本扩展

### 反目标（做出来算失败）

- 需要管理员权限才能安装或使用
- 安装包 > 30 MB
- 启动到可交互 > 400ms（冷启动，SSD）
- 解压大包时界面卡死或无进度
- 为了格式覆盖去捆绑 7z.exe 之类的第三方可执行文件
- 出现「是否购买」类任何收费暗示

## 3. 约束

| 约束 | 说明 |
|---|---|
| 语言 | Rust（引擎 + 后端），TypeScript/CSS（UI） |
| 版本要求 | Rust 1.100.1+ / Node 22+ |
| UI 框架 | Tauri 2.x |
| 许可 | 双许可 MIT OR Apache-2.0 |
| RAR | 只能解压，不能创建（UnRAR 授权明确禁止做 RAR 兼容压缩器） |
| 平台 | Windows 10 1809+ / macOS 12+ / Linux（glibc 2.31+） |
| 分发 | GitHub Releases + 自动更新清单，不要求代码签名 |

## 4. 方案选择（已定）

### 4.1 UI 技术栈

| 方案 | 优点 | 代价 | 结论 |
|---|---|---|---|
| **Tauri + Web 前端** | CSS 能做出任意视觉；虚拟滚动、拖拽、动画生态成熟；包体小 | 需维护 TS/CSS；Linux 依赖 webkit2gtk | **采用** |
| Slint | 原生自绘、性能好 | 生态小、复杂表格要自造；GPLv3 传染 | 否 |
| Iced | 纯 Rust、MIT | 观感偏工具、大表格虚拟化要自写 | 否 |
| egui | 上手最快 | 视觉像调试器，不适合消费级产品 | 否 |

选择理由：本产品的唯一护城河是视觉与手感，这是 Web 前端的强项；引擎是纯 Rust，不吃框架亏。

### 4.2 压缩引擎

| 方案 | 结论 |
|---|---|
| **纯 Rust 实现** | **采用**：进度、取消、编码探测、加密全部可控，打包简单，无外部依赖 |
| 侧挂 7-Zip 可执行文件 | 否：一天覆盖全部格式，但把核心能力外包，且难以精细控制 |

冷门只读格式（lzh、cab、iso）用 Cargo feature 按需编译，不阻塞主线。

「纯 Rust」的准确含义是**不拉起外部进程**，允许静态链接 C/C++ 参考实现（UnRAR 引擎本身即 C++）。当候选 crate 达不到要求时，退路顺序为：换 crate → 静态链接参考实现 → 降级该能力并在界面明确标注。任何情况下不允许回退到调用 `7z.exe` 之类的第三方可执行文件。

### 4.3 视觉方向（已确认）

同一套骨架、两套皮肤：

- **浅色**：Mica 质感、8px 圆角、系统蓝 `#0F62C8`、克制留白
- **深色**：石墨底 `#0E1114`、琥珀强调 `#E8A33D`、等密度
- 两套共用 32px 行高、同一套工具栏与状态栏
- 压缩率细条作为两套共有的信息元素保留

> 强调色是「分家」方案（浅色蓝 / 深色琥珀）。若日后要统一品牌色，只需改 token，不动组件。

## 5. 交互模型

### 5.1 三个入口

1. **主窗口**：浏览包内文件、解压、压缩、拖进拖出
2. **系统外壳**：右键菜单、「解压到…」「解压到当前文件夹」「添加到压缩包」
3. **双击处理器**：用户双击压缩包时按配置执行

### 5.2 双击行为（一等设置项）

每个行为可绑定一组参数：

```toml
# settings.toml（示意）
[double_click]
default_action = "extract_here"   # open | extract_here | extract_to_folder | ask | none

[double_click.params]
destination      = "{archive_dir}"   # 支持 {archive_dir} {archive_name} {user_downloads}
conflict         = "ask"             # overwrite | skip | rename | ask
delete_source    = false
encoding         = "auto"            # auto | utf8 | gbk | big5 | shift_jis | cp437
open_folder_after = true

[double_click.overrides]
# 按扩展名覆盖
"7z" = { default_action = "open" }
```

`ask` 会弹出精简确认框：目标路径、冲突策略、密码、编码。

### 5.3 主窗口布局

- 标题栏：文件名 + 所在目录
- 工具栏：`解压到…`（主）、`添加`、`测试`、`删除`、`更多`
- 面包屑：包内路径（支持进入文件夹）
- 文件表：名称 / 大小 / 压缩后 / 压缩率 / 修改时间，虚拟滚动
- 状态栏：项目数、选中数、总大小与压缩率
- 拖入窗口空白处 = 压缩；拖出条目 = 解压到目标

### 5.4 原地编辑

`添加` / `删除` / `重命名` 是对**已打开的压缩包**做修改，不是新建。

| 格式 | 实现方式 | 说明 |
|---|---|---|
| zip | 追加条目 + 重写中央目录；删除走全量重写 | 增删都较快 |
| 7z | 全量重写：读全部条目 → 写临时包 → 原子替换 | solid 包等于解压再压缩，大包耗时长 |
| tar | 追加 / 重写，速度快 | |
| rar | 不支持；按钮禁用并说明原因 | 授权不允许写 |

规则：

- 修改前把原包复制为临时备份，写入同目录临时文件，`fsync` 后原子替换，成功后才删备份
- 超过 1 GB 或 solid 7z 时，操作前明确提示预计耗时
- 编辑期间锁定该包，禁止并发写
- 失败时回滚到备份，原包保持可用

### 5.5 任务窗口

外壳发起的操作（右键、双击、拖拽）不打开主窗口，而是弹一个独立小窗口（约 420×260）：

- 内容：文件名、操作类型、进度条、速度、剩余时间、取消
- 需要密码或冲突策略时，在同一窗口内联询问，不另开对话框
- 成功：显示结果与「打开文件夹」，3 秒后自动关闭（鼠标悬停时暂停关闭）
- 失败：窗口保留，显示本地化错误与「重试 / 查看日志」
- 主窗口关闭即退出，不常驻托盘；有任务在跑时先确认
- 单实例：主窗口已打开时新任务入队；外壳任务默认串行，避免磁盘打满

## 6. 格式支持矩阵

| 能力 | 格式 | 阶段 |
|---|---|---|
| 读 + 写 | zip、7z、tar、tar.gz/tgz、tar.bz2、tar.xz、tar.zst、gz、bz2、xz、zst | P0–P1 |
| 只读 | rar / rar5、iso、cab、lzh、cpio、ar/deb | P1–1.x |
| 分卷 | zip、7z、rar（分卷读取）；zip、7z（分卷创建） | 1.x |
| 加密（读） | zip（AES-256 / ZipCrypto）、7z（AES-256）、rar | P1 |
| 加密（写） | zip（ZipCrypto）P1；zip（AES-256）、7z（AES-256 及加密头）1.x | P1 / 1.x |
| 文件名编码 | UTF-8 标志位优先；否则探测 GBK / Big5 / Shift-JIS / CP437；界面可手动覆盖 | P0 |
| 原地编辑 | zip、7z、tar（见 §5.4） | P2 |

候选 crate（构建时验证维护状态与许可）：

`zip`、`sevenz-rust`、`unrar-rs`（只读，受 UnRAR 授权约束）、`tar`、`flate2`、`bzip2`、`xz2`、`zstd`、`iso9660`、`cab`、`delharc`、`cpio`、`ar`

**许可注意**：`unrar-rs` 为 Apache-2.0 + UnRAR 限制条款，要求「不得用于开发 RAR 兼容压缩器」。本项目只读，合规；README 与安装包须附该声明。

## 7. 架构

### 7.1 仓库结构

```
zex-arc/
├── Cargo.toml                 # workspace
├── crates/
│   ├── zex-core/              # 格式探测、读取、解压、压缩、任务模型
│   ├── zex-formats/           # 各格式适配器（feature-gated）
│   ├── zex-shell-win/         # Windows 右键菜单 + 文件关联
│   └── zex-cli/               # 可选，供脚本与测试使用
├── apps/desktop/
│   ├── src/                   # 前端（TS）
│   └── src-tauri/             # Tauri 壳
└── docs/
```

### 7.2 核心抽象

```rust
pub trait ArchiveReader {
    fn entries(&mut self) -> Result<Vec<Entry>>;
    fn read_entry(&mut self, entry: &Entry, out: &mut dyn Write) -> Result<()>;
    fn extract(&mut self, opts: ExtractOptions, progress: &ProgressSink, cancel: &CancelToken) -> Result<ExtractReport>;
}

pub struct Entry {
    pub path: ArcPath,          // 已解码、已校验（不含 ..、绝对路径）
    pub size: u64,
    pub compressed: Option<u64>,
    pub mtime: Option<SystemTime>,
    pub is_dir: bool,
    pub encrypted: bool,
}

pub struct ExtractOptions {
    pub dest: PathBuf,
    pub conflict: ConflictPolicy,   // Overwrite | Skip | Rename | Ask
    pub password: Option<String>,
    pub encoding: EncodingHint,     // Auto | Utf8 | Gbk | ShiftJis | Cp437 | ...
    pub preserve_permissions: bool,
    pub dry_run: bool,
}

pub trait ArchiveUpdater {
    fn add(&mut self, sources: &[PathBuf], opts: &UpdateOptions) -> Result<()>;
    fn remove(&mut self, paths: &[ArcPath]) -> Result<()>;
    fn commit(self, progress: &ProgressSink, cancel: &CancelToken) -> Result<UpdateReport>;
}
```

### 7.3 错误模型（i18n 关键）

Rust 侧**不返回面向用户的自然语言**，只返回结构化错误：

```rust
pub struct ArchiveError {
    pub kind: ErrorKind,          // WrongPassword | Corrupt | Unsupported | Io | ...
    pub entry: Option<ArcPath>,
    pub detail: String,           // 仅用于日志，不进 UI
}
```

UI 依据 `kind` + `entry` 查本地化文案并填参数。

### 7.4 进程模型

- 单实例；第二次启动带文件参数时，通过 IPC 把路径交给已运行实例
- 两种窗口：主窗口（单文档，打开新包替换当前视图）与任务窗口（外壳发起，短生命周期）
- 任务在 Rust 侧线程池执行，进度经 Tauri event 推给对应窗口
- 外壳任务串行排队；主窗口内任务可并行（默认 = CPU 核数，可配置）
- 取消使用 `Arc<AtomicBool>` + 每 N 字节检查一次
- 任务不持久化，进程退出即放弃

### 7.5 远期扩展点

- `zex-core` 不依赖 Tauri、不依赖 UI，可编译为 C ABI（`zex-ffi`），供未来 HarmonyOS ArkUI 通过 NAPI 调用
- 自研格式以 `Codec` trait 注册，不触碰既有 UI 代码

## 8. 主题包系统

- 主题包 = 一份 `theme.json`（颜色、圆角、密度、强调色、图标变体）+ 一组资源文件
- 内置 `light` / `dark` 两个包，默认跟随系统；也可手动固定为浅色或深色
- 全部颜色/间距/圆角/字号定义为 CSS 自定义属性（design token），组件只引用 token
- `<html data-theme="light|dark">`，由 `ThemeProvider` 决定；来源三档：`system` / `light` / `dark`
- 深色不是反相：背景 `#0E1114`、面板 `#14181C`、描边 `#232A31`、文字 `#E6EAEE`、强调 `#E8A33D`
- 浅色：背景 `#F3F3F3`、面板 `#FFFFFF`、描边 `#E4E4E4`、文字 `#1B1B1B`、强调 `#0F62C8`
- **应用图标属于主题包的一部分**，见 §16

### 8.1 图标在主题包中的边界

| 位置 | 能否运行时切换 | 机制 |
|---|---|---|
| 主窗口 / 任务窗口图标 | 能 | Tauri `set_icon`，按打开的格式取对应图标 |
| 任务栏聚合图标 | 能 | 随窗口图标 |
| 托盘图标 | 能 | 主题事件驱动 |
| 资源管理器中的文件图标 | 能 | 重写 `DefaultIcon` 注册表 + `SHChangeNotify` 刷新 |
| `.exe` 文件图标、快捷方式图标 | 不能 | 构建期写入，安装时固定 |

因此设置里切换图标会影响窗口、托盘和资源管理器里的文件图标；`.exe` 和快捷方式用构建时的默认图标。默认「包裹」，可通过构建参数换。

主题包格式对外开放，为 1.x 的第三方主题留口子。

## 9. i18n 设计

### 9.1 范围

- 首发：`zh-CN`、`en`
- 架构支持任意语言；后续 `zh-TW`、`ja`、`ko`、`de`、`fr`、`ru` 由社区贡献
- 不含 RTL（保留 `dir` 属性与布局逻辑，随时可加）

### 9.2 前端

- `i18next` + 语言包 JSON，按命名空间拆分（`common`、`archive`、`settings`、`errors`、`shell`）
- 缺键回退链：当前语言 → `en` → 键名（开发期显式报错）
- 构建期校验：所有语言包键集合必须与 `zh-CN` 一致，CI 失败即阻断

### 9.3 后端

- Rust 不产生 UI 文案（见 §7.3）
- 安装包、右键菜单、文件关联名称属于系统层文案，单独维护编译期字符串表，按系统 UI 语言选择

### 9.4 格式化

- 数字、日期、相对时间走 `Intl.*`
- 字节大小自实现格式化器，遵守 locale 的小数分隔符（`1.2 MB` vs `1,2 MB`）
- 时间戳按本地时区显示，悬停显示绝对时间

### 9.5 布局约束

- 禁止固定宽度按钮/表头；用 `min-width` + `flex`
- CI 增加伪本地化（`en-XA`，字符膨胀 ~30%）截图回归，防止溢出
- 字体按脚本分栈：拉丁用系统 UI 字体，CJK 用系统中日韩字体；不打包 CJK 字体（体积不可接受）

### 9.6 压缩包文件名编码 ≠ UI 语言

这是两件独立的事：UI 是中文，不代表包里文件名是 GBK。探测逻辑只依据压缩包内的 UTF-8 标志位、启发式字节检查与用户手动覆盖，绝不跟随系统 locale 猜测。

## 10. 平台集成

### Windows（P0–P2）

- 文件关联写 `HKCU\Software\Classes`，按用户生效，不需要管理员
- 右键菜单：P2 使用传统 shell verb，写 `HKCU` 注册，免签名、免管理员。Win11 顶层现代菜单需要带包身份的 MSIX sparse package，与「免签名、按用户安装」冲突，列为 1.x 可选项，不作为 v1 验收标准
- 安装包：NSIS（Tauri 自带），支持按用户安装
- 长路径：统一加 `\\?\` 前缀处理 >260 字符

### macOS（1.x）

- 注册 UTI，成为 `.zip`/`.7z` 等的可选默认应用
- 提供 Finder 快速操作（Automator Action / Services）
- 不做 Apple 公证；文档说明「右键 → 打开」绕过 Gatekeeper

### Linux（1.x）

- `.desktop` + MIME 关联
- 文件管理器插件（Nautilus / Dolphin）列为后续可选

## 11. 可靠性与安全

- **路径穿越**：条目路径解码后规范化，拒绝 `..`、绝对路径、盘符、NTFS 保留名
- **符号链接**：默认不跟随、不创建；tar 需显式开启
- **压缩炸弹**：默认限制单包解压总量（可配置）、压缩比阈值、条目数上限；超限需用户确认
- **取消/中断**：已写出的部分文件清理，不留半成品
- **崩溃恢复**：任务不持久化；进程退出即放弃，下次重来
- **密码错误**：明确区分「密码错误」与「文件损坏」

## 12. 性能

- 条目列表懒加载；solid 压缩包只读头，按需顺序解压
- 前端表格虚拟滚动，10 万条目可用
- 非 solid 格式并行解压（默认 = CPU 核数，可配置）
- 进度节流到 ~30fps，避免 IPC 洪泛
- 冷启动目标：< 400ms 到可交互

## 13. 测试

- 每种格式一组金标准样本（fixture），断言解压结果哈希
- 格式探测与解析器做 fuzz（`cargo-fuzz`）
- 路径穿越、炸弹、畸形头部的安全用例
- 前端组件用 Vitest；关键流程手工冒烟清单
- CI 矩阵：Windows / macOS / Ubuntu 构建 + 测试

## 14. 发布

- GitHub Releases：v1 只发 Windows 安装包，macOS / Linux 在 1.x 追加
- Tauri Updater + 签名更新清单（用免费方案）
- 版本语义：`0.x` 期间 API 与配置格式可能变；配置带 `schema_version` 并自动迁移
- 不收集遥测

## 15. 阶段划分

| 阶段 | 内容 | 完成标准 |
|---|---|---|
| **P0** | workspace 骨架、Tauri 壳、主题系统、i18n 脚手架、zip/tar 读取与解压、主窗口文件表 | 能打开 zip 看到列表并解压到指定目录 |
| **P1** | 7z、rar 只读、gz/xz/zst、加密读取、编码探测与切换、双击处理器、设置页、任务窗口、图标系统（应用 3 套 + 格式图标 + 类型图标） | 日常可替代现有工具 |
| **P2** | 压缩写入、原地编辑（zip/7z/tar）、Windows 右键菜单、文件关联（含格式图标注册）、冲突策略、拖拽、自动更新 | Windows 上可设为默认，发布 1.0 |
| **1.x** | 分卷、macOS / Linux 打包、iso/cab/lzh、预览、性能打磨 | 三端可用 |
| **远期** | HarmonyOS 壳、自研格式 | 另立项目 |

## 16. 图标系统

图标全部由主题包提供，分三层。每层都是 SVG 源文件 + 构建脚本生成位图，不手工维护多套。

```
theme/<name>/
├── theme.json          # 颜色、圆角、密度、强调色、默认图标变体
├── app/                # 应用图标，3 套
│   ├── parcel/         # 包裹（默认）
│   ├── merge/          # 归并
│   └── zipper/         # 拉链
├── formats/            # 压缩格式图标
└── types/              # 包内文件类型图标
```

### 16.1 应用图标（3 套，可切换）

| 名称 | 描述 | 定位 |
|---|---|---|
| 包裹 | 浅色箱体 + 暖色封条 | **默认**；最直白，16px 下最稳 |
| 归并 | 几条散条收成一块 | 最几何、最"工具" |
| 拉链 | 斜向拉链，一半亮一半暗 | 最有性格，小尺寸下退化为斜纹 |

每套提供 16 / 24 / 32 / 48 / 64 / 128 / 256 的 PNG，以及 `.ico`、`.icns`。

### 16.2 压缩格式图标

每种格式一枚，用在两个地方：

- 资源管理器里的文件图标（按扩展名注册 `DefaultIcon`）
- 打开该格式时的窗口 / 任务栏图标

v1 覆盖：`zip`、`7z`、`rar`、`tar`、`tgz`、`gz`、`iso` + 通用兜底，共 8 枚。其余格式（bz2、xz、zst、cab、lzh、cpio、deb）在 1.x 补齐，未覆盖的落到通用图标。

设计规则：

- 共用同一底座（和应用图标同族），格式靠「封条颜色 + 一个轮廓特征」区分
- 16px 下颜色是唯一可靠的线索，所以各格式的色相必须互相拉得开，不能只是明度差
- 同一枚图标要在浅色与深色资源管理器里都成立，因此不做透明背景的细线图形，一律用实底
- 用户可在设置里关掉「按格式区分」，退回单一图标

### 16.3 包内文件类型图标

仅界面内使用，SVG 即可：文件夹、文档、表格、演示、图片、音视频、音频、压缩包、文本/代码、未知。

这类图标不参与系统注册，只跟随主题包。

### 16.4 产物

- `.ico` 覆盖 16–256；`.icns` 覆盖 macOS 全套
- `.exe` 与快捷方式使用构建默认值（包裹），其余位置运行时可切换，见 §8.1

## 17. 留给实现者的决定

以下不改变产品形态，由实现者在计划阶段定：

- 前端框架具体选型（React / Svelte / Solid），建议 React + `@tanstack/react-virtual`
- 状态管理（Zustand 即可，不引入重型方案）
- 设置存储位置与迁移细节
- 具体 crate 版本与 feature 组合
- NSIS 安装包文案与目录结构
- CI 提供商（GitHub Actions 默认）

## 18. 未决问题

1. 是否在 1.0 前支持简体中文以外的 CJK 语言
