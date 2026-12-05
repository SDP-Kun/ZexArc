# 压缩写入设计

> 状态：待确认  
> 日期：2026-12-05  
> 范围：新建 ZIP / TAR.GZ / 7z，以及向当前打开的归档追加文件或文件夹。

## 1. 意图

ZexArch 目前只能浏览与解压。本次补齐写入能力，让「方寸」成为完整的压缩工具：用户可以在应用内新建压缩包，也可以把文件拖进已打开的归档里直接追加。RAR 只能读，UnRAR 许可明确禁止创建 RAR 兼容压缩器，因此写入只覆盖 ZIP、TAR.GZ、7z。

成功标准：用户从工具栏点「压缩」、或把普通文件/文件夹拖进窗口，能在不阻塞界面的情况下得到一个可被本应用重新打开、条目与内容都正确的压缩包；对已打开的归档追加后，原条目仍然完整，新条目出现，失败或取消时原文件不被破坏。

## 2. 范围

### 2.1 目标

- 新建 ZIP（Deflate / Store）、TAR.GZ、7z（LZMA2）。
- 压缩级别三档：快速、标准、最大。
- 递归文件夹，保留空目录、相对路径、修改时间（能保留时）。
- 向**当前打开的归档**追加文件或文件夹；只支持 ZIP、TAR.GZ、7z。
- 后台任务、进度（总字节 / 当前文件）、取消、完成后打开所在文件夹。
- 原子替换：先写临时文件，成功后才替换目标；取消或失败不留下半成品。
- 新建入口：工具栏「压缩」按钮、把普通文件/文件夹拖进窗口。
- 追加入口：已打开归档时，工具栏出现「添加」按钮（仅 ZIP / TAR.GZ / 7z 可用），或把普通文件/文件夹拖进窗口。追加模式不做「新建 / 追加」切换，两个入口各自语义固定。

### 2.2 非目标

- 加密写入（ZIP AES、7z 密码）。v1 不提供，遇到加密归档拒绝追加。
- RAR 创建。
- 删除或重命名归档内已有条目；只做「添加」。
- Windows 右键菜单、文件关联注册、拖出解压。
- 分卷、恢复记录、压缩过滤器、NTFS ACL/ADS 保留。
- 保留 Unix 权限位（Windows 优先；可写合理默认值）。
- 对非 UTF-8 源文件名做编码转换（v1 只接受可表示为 UTF-8 的路径）。

### 2.3 反目标

- 追加失败导致原归档损坏或被截断。
- 把整个文件读进内存再压缩。
- 在 UI 线程做压缩或遍历。
- 同名条目静默覆盖而不告知。
- 为了追加 ZIP 走「原始字节追加」而让三种格式行为不一致。

## 3. 现状与约束

- `zex-formats` 目前只有 reader。`zip` 已启用 `deflate`、`time`、`aes-crypto`；`tar`、`flate2`、`xz2`、`zstd` 已在依赖里。
- `sevenz-rust2` 的 `compress` 特性目前只在 `[dev-dependencies]`；生产依赖需要加上。其 `ArchiveWriter` 支持 `push_archive_entry(ArchiveEntry, Option<Read>)` 与 `finish()`；`EncoderConfiguration` 可由 `Lzma2Options::from_level(0-9)` 构造。
- `zex-app::archive::OpenedArchive` 已能按格式打开并流式读取；`run_extract` 已有进度、取消、冲突策略。
- `zex-core::ArcPath` 负责归档内部路径的规范化与安全校验（拒绝 `..`、绝对路径、保留设备名、结尾空格/点）。
- 7z solid 包无法只追加一段：必须解压旧条目再重新压缩。大包会慢，这是格式本身的限制。
- Windows 上 `fs::rename` 不能覆盖已存在文件，原子替换需要 `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`；项目已有 `windows-sys` 依赖。
- UI 后台任务用 `jobs.rs` 的 mpsc 命令/事件；解压进度与取消已有现成模式。

## 4. 方案

### 4.1 写入层：统一管线（采用）

在 `zex-formats` 增加一层 `ArchiveWriter` 抽象，ZIP、TAR.GZ、7z 各实现一份；`zex-app` 只写一套遍历、进度、取消、临时文件与原子替换逻辑。追加复用同一套 writer。

- 优点：三种格式行为一致；以后加加密、删除、重命名只改 writer 层；进度与取消只有一处实现。
- 代价：抽象要先设计对；7z 的 pull 式 API 需要适配。

### 4.2 备选：每格式各写一套

每个格式各自实现遍历、进度、取消、替换、追加。上手快，但三份重复逻辑，错误处理容易不一致，后续加密要改三处。不采用。

### 4.3 备选：外挂 7z.exe

ZIP 原生，7z / tar.gz 调外部 `7z.exe`。绿色单 exe 要捆绑额外二进制，体积、许可、进度解析、取消都变差，和「单 exe」目标冲突。不采用。

### 4.4 追加策略：临时目录重建（采用）

追加时先把旧归档完整解压到临时目录，再把「旧内容 + 新源」一起写入新的临时归档，成功后原子替换原文件。

- 优点：三种格式完全统一；直接复用现成的解压管线（含安全路径校验）；不需要给 reader 增加 `Read` 适配，也不需要处理 pull/push 不匹配。
- 代价：需要与解压后大小相当的临时磁盘空间，且旧条目会被重新压缩（7z solid 尤其慢）。v1 接受；后续可优化为「流式复制条目」。
- 不采用 ZIP 原始字节追加：只对 ZIP 有效，7z / tar.gz 仍要重写，维护两套不划算。
- 不采用「reader 流式喂给 writer」：现有 reader 只提供 `read_entry(path, &mut Write)`，7z writer 需要 `Read`，适配需要线程管道或整条目缓冲，复杂度高于收益。

## 5. 详细设计

### 5.1 zex-formats 写入层

新增 `crates/zex-formats/src/write/mod.rs` 与三个实现文件。

```rust
pub enum OutputFormat { Zip, TarGz, SevenZ }

pub enum CompressionLevel { Fast, Normal, Max }

pub trait ArchiveWriter {
    fn add_dir(&mut self, path: &str, mtime: Option<i64>) -> Result<(), ArchiveError>;
    fn add_file(
        &mut self,
        path: &str,
        mtime: Option<(i64, MtimeKind)>,
        size: u64,
        data: &mut dyn Read,
    ) -> Result<(), ArchiveError>;
    fn finish(self: Box<Self>) -> Result<(), ArchiveError>;
}

pub fn create_writer(
    output: &Path,
    format: OutputFormat,
    level: CompressionLevel,
) -> Result<Box<dyn ArchiveWriter>, ArchiveError>;
```

- 路径一律使用 `/`，由调用方先用 `ArcPath` 校验并转成字符串；writer 只负责写入，不再做安全校验。
- `mtime` 为 Unix 秒 + `MtimeKind`；为 `None` 时使用当前时间。
- ZIP 的 `WallClock` 值按原样写回 DOS 时间；`Unix` 值先转成本地墙钟再写入（`time` 的 `local-offset` 特性，取不到本地偏移时回退 UTC）。TAR.GZ / 7z 的 `WallClock` 值按 UTC 处理，实际只会出现在 ZIP 追加上下文。
- 不支持在写入过程中取消：取消由调用方在条目之间和复制循环中检查，未完成的临时文件由调用方删除。

#### ZIP

- `zip::ZipWriter<File>`；每个文件 `start_file`，目录 `add_directory`。
- `SimpleFileOptions::compression_method(Deflated)`；级别映射 `Fast=1, Normal=6, Max=9`，`Store` 作为「无压缩」预留但不暴露到 UI。
- 有 mtime 时用 `zip::DateTime` 写入；无效时间回退当前时间。
- `finish()` 调用 `ZipWriter::finish`。

#### TAR.GZ

- `flate2::write::GzEncoder<File>` + `tar::Builder`。
- 每个条目构造 `tar::Header`：`set_size`、`set_mtime`、`set_mode(0o644/0o755)`、`set_entry_type`；目录写 `Directory` 类型。
- 级别映射 `Fast=1, Normal=6, Max=9`，`flate2::Compression::new(level)`。
- `finish()` 先 `Builder::finish`，再 `GzEncoder::finish`。

#### 7z

- 生产依赖启用 `sevenz-rust2` 的 `compress` 特性。
- `ArchiveWriter::create(output)`；`set_content_methods(vec![Lzma2Options::from_level(level).into()])`。
- 文件：`ArchiveEntry::new_file(name)`，设置 `has_last_modified_date` 与 `last_modified_date`（能转换时），`push_archive_entry(entry, Some(reader))`。
- 目录：`ArchiveEntry::new_directory(name)`，reader 传 `None`。
- 级别映射 `Fast=1, Normal=6, Max=9`。
- `finish()` 调用 `ArchiveWriter::finish`。
- 如果 `NtTime` 转换 API 不顺手，v1 可以只写默认时间；在代码注释里标明，避免为了时间戳卡住主线。

### 5.2 zex-app 创建任务

新增 `crates/zex-app/src/create_job.rs`。

```rust
pub struct CreateRequest {
    pub sources: Vec<PathBuf>,
    /// 归档输出路径。追加模式下等于原归档路径。
    pub output: PathBuf,
    pub format: OutputFormat,
    pub level: CompressionLevel,
    /// Some(归档路径) 表示追加到该归档。
    pub append_to: Option<PathBuf>,
    /// 读取旧归档时沿用的编码提示（与当前列表一致）。
    pub encoding: Option<String>,
    /// 新建时是否已获得覆盖确认；追加模式忽略此字段。
    pub overwrite: bool,
}

pub struct CreateProgress {
    pub processed: u64,
    pub total: u64,
    pub current: String,
}

pub struct CreateReport {
    pub output: PathBuf,
    pub entries: usize,
    pub bytes: u64,
    pub skipped_symlinks: usize,
}

pub fn run_create(
    request: &CreateRequest,
    progress: &mut dyn FnMut(CreateProgress),
    cancel: &CancelToken,
) -> Result<CreateReport, CreateError>;
```

#### 5.2.1 源路径规划

- 单个文件夹作为源：归档内包含该文件夹本身作为根（`Photos/…`），和资源管理器「压缩到 ZIP」一致。
- 单个文件或多个文件作为源：每个文件以自己的文件名位于归档根。
- 追加时解压出的旧内容：以一个「根容器」加入，`include_root = false`，旧条目保持原路径。
- 单个文件夹内的空目录也要写入，保证结构完整。
- 跳过符号链接、junction、其他重解析点，计入 `skipped_symlinks`，不中断任务。
- 源路径必须是合法 UTF-8；否则该条目报 `InvalidName` 并整体失败（v1 不猜编码）。
- 新建时若两个源产生同一归档路径，直接报错，列出冲突名；不静默改名。
- 追加时的冲突规则（新源优先）：
  - 文件 `A` 对旧文件 `A`：替换。
  - 文件夹 `A/` 对旧 `A/...`：合并；同名子项替换，旧的其他子项保留。
  - 新文件 `A` 对旧目录 `A/`：旧目录条目及所有 `A/...` 子项全部丢弃（否则同一路径既是文件又是目录，归档自相矛盾）。
  - 新目录 `A/` 对旧文件 `A`：旧文件丢弃。
  - 判重与冲突匹配一律按小写路径比较（Windows 语义）。

#### 5.2.2 写入流程

1. 校验：源非空、输出路径合法、输出扩展名与格式匹配、追加目标存在。
2. 追加：用 `request.encoding` 打开旧归档；拒绝加密、RAR、单文件压缩流；按旧 listing 推导解压限额（条目数 = 旧条目数 + 新计划条目数 + 余量，总字节 = 旧大小之和 + 新计划大小 + 1 GiB，比例沿用默认值），解压到 `%TEMP%\ZexArch\create-<pid>-<n>`；按 listing 的 mtime/mtime_kind 校正临时文件时间（能保留时）。
   - 追加契约：只保证普通文件与目录；符号链接、硬链接、特殊文件、ZIP 注释、extra field、PAX xattr 等元数据不保留。对话框需显示这条限制；解压失败则整体中止，原归档不变。
3. 遍历源，生成 `EntryPlan` 列表：归档路径、磁盘路径、大小、mtime、是否目录。
4. 计算总字节数，作为进度分母。
5. 在输出同目录创建 `<output>.zexpart`；`create_writer` 指向它。
6. 逐条目写入；目录直接 `add_dir`；文件打开 `File`，用 1 MiB 缓冲循环复制到 writer，并在循环中检查取消。
7. 进度节流：至少每 100ms 或每 1 MiB 回调一次，避免 UI 事件风暴。
8. 全部完成：`finish()`，关闭文件；原子替换目标。
9. 任一步失败或取消：删除 `.zexpart`；追加场景同时删除临时目录；原文件保持不变。
10. 返回 `CreateReport`。

#### 5.2.3 原子替换

新增 `atomic_replace(temp: &Path, target: &Path) -> Result<(), CreateError>`：

- Windows：`MoveFileExW(temp, target, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)`。
- 非 Windows：`fs::rename`。
- 目标不存在时同样适用。

#### 5.2.4 临时目录

- 位置：`%TEMP%\ZexArch\create\<pid>-<nanos>`（与打开缓存分开）。
- 无论成功、失败、取消，`Drop` 守卫负责删除。
- 启动时顺带清理 7 天前的 `create` 目录（和现有 open 缓存清理并列）。

#### 5.2.5 错误类型

```rust
pub enum CreateError {
    NoSources,
    SourceMissing(PathBuf),
    DuplicateEntry(String),
    InvalidName(PathBuf),
    UnsupportedFormat(String),
    EncryptedAppend,
    OutputExists,          // UI 先行确认；并发下仍可能命中
    Io(String),
    Cancelled,
}
```

错误文案由 UI 映射到 i18n；`Cancelled` 不弹错误对话框。

### 5.3 UI

#### 5.3.1 工具栏与拖放

- `header.rs` 增加 `HeaderAction::Compress`（始终可用，新建）与 `HeaderAction::AddToArchive`（仅在打开的归档为 ZIP / TAR.GZ / 7z 时可用；RAR 与单文件流显示禁用态与提示）。
- 拖放规则：
  - 当前没有归档，且只拖入一个受支持的压缩包 → 走现有打开逻辑。
  - 其他情况 → 打开「压缩」对话框，把所有拖入路径作为源。
  - 已有归档，拖入的路径里不含受支持压缩包 → 追加模式。
  - 已有归档，拖入内容含压缩包 → 按「压缩所有拖入项」处理（避免一个拖放同时触发两种语义）。
- 同一时间只允许一个后台任务：解压进行中禁用压缩，压缩进行中禁用解压。

#### 5.3.2 压缩对话框

新增 `ui/compress_dialog.rs`，状态：

```rust
pub struct CompressState {
    pub sources: Vec<PathBuf>,
    pub output: String,
    pub format: OutputFormat,
    pub level: CompressionLevel,
    pub append_to: Option<PathBuf>, // Some => 追加模式
    pub overwrite_pending: bool,
}
```

布局（沿用现有对话框样式）：

- 标题：新建压缩包 / 添加到压缩包。
- 源列表：可滚动，每行显示路径与「移除」；底部「添加文件」「添加文件夹」。
- 输出（仅新建）：文本框 + 「浏览…」；`rfd::FileDialog::save_file()`，按格式设置扩展名过滤。
- 格式（仅新建）：胶囊组 ZIP / TAR.GZ / 7Z。
- 压缩级别：胶囊组 快速 / 标准 / 最大（追加时同样可选，因为会重压全部条目）。
- 追加模式提示：「将写入 <归档名>，原条目会保留」。
- 底部：取消 / 开始压缩（主按钮）；源为空或输出为空时禁用。
- 输出已存在时弹出确认覆盖；确认后置 `overwrite_pending = true` 再启动。

输出默认值：

- 单文件夹：`<父目录>/<文件夹名>.zip`。
- 单文件：`<父目录>/<文件名去扩展名>.zip`。
- 多源：第一个源的父目录下 `archive.zip`。
- 追加：当前归档路径，只读展示。

#### 5.3.3 进度与完成

- `jobs.rs` 新增：
  - `Command::Create(CreateRequest)`
  - `Event::CreateProgress(CreateProgress)`
  - `Event::CreateDone(CreateReport)`
  - `Event::CreateFailed { message }`
- 复用现有进度面板：总进度条 + 当前文件名 + 已处理/总字节 + 取消按钮。
- 完成：显示「压缩完成」、条目数/大小、按钮「打开所在文件夹」「关闭」。
  - 追加完成后：立即用 `encoding = None`（writer 统一输出 UTF-8）重新列出当前归档，保留仍然存在的 `current_dir`，清空选中；重列失败则显示错误。追加对话框的编码提示沿用当前 `encoding_hint`。
  - 新建完成后：不自动打开新包；完成面板提供「打开压缩包」（新窗口/当前窗口打开）与「打开所在文件夹」。
- 失败：显示错误文案与「关闭」；取消不显示错误。
- 取消按钮复用 `CancelToken`。

#### 5.3.4 i18n

新增键（中英各一份）：`Compress`、`CreateArchive`、`AddToArchive`、`Sources`、`AddFiles`、`AddFolder`、`Remove`、`Output`、`Format`、`Level`、`LevelFast`、`LevelNormal`、`LevelMax`、`StartCompress`、`CompressDone`、`CompressFailed`、`CompressEmptySources`、`CompressOutputExists`、`CompressOverwrite`、`OpenOutputFolder`、`AppendKeepsEntries`、`AppendEncryptedUnsupported`、`RarWriteUnsupported`、`DuplicateEntryNames`、`InvalidSourceName`、`SkippedSymlinks`。

### 5.4 设置

v1 不新增设置项。默认格式 ZIP、级别「标准」；对话框内选择不持久化（后续可加「记住上次选择」）。

## 6. 测试计划

### 6.1 zex-formats

- 三种格式各自 roundtrip：写入临时文件 → 用现有 reader 列出条目并读取内容，核对名称、字节、目录、空文件、空目录。
- 非 ASCII 名称（中文、空格）与嵌套目录。
- 7z 用 `compress` 特性生产构建可写；roundtrip 测试同时覆盖读取。
- 大文件（> 1 MiB）确认不是一次性读入内存（可按代码审查，不做内存断言）。

### 6.2 zex-app

- 源规划：单文件夹包含根；单文件/多文件在根；重复名报错；空目录保留；symlink 跳过计数。
- 追加：旧条目全部保留；新条目出现；同名时新源覆盖旧条目；加密归档拒绝；RAR 拒绝；取消后原文件哈希不变。
- 原子替换：目标已存在时被替换；失败时原文件仍在、`.zexpart` 被删除。
- 临时目录在成功、失败、取消后都不残留。

### 6.3 手工验证

- 用包含中文名、空目录、大文件的测试目录分别新建 ZIP / TAR.GZ / 7z，逐个在应用中打开核对。
- 对每种格式追加一次，核对旧条目和新条目。
- 压缩中取消，确认原文件未损坏、无临时文件。
- 拖放普通文件、文件夹、混合内容各一次。

## 7. 实现顺序（给计划的输入）

1. `zex-formats`：`compress` 特性转生产依赖；`write` 模块与三种 writer；roundtrip 测试。
2. `zex-app`：`create_job` 源规划、写入、进度、取消；单元测试。
3. `zex-app`：追加（解压到临时目录 + 重建 + 原子替换）与测试。
4. `jobs` / `ui`：命令事件、对话框、拖放、进度、i18n。
5. `cargo fmt` / clippy / 全量测试 / release 打包 / 手工验证。

## 8. 留给实现者的决定

- `rfd` 多选文件与选目录的具体 API 组合。
- 7z `NtTime` 的构造方式；转换不顺时 v1 省略 mtime。
- 进度节流的具体时间/字节阈值。
- 源列表的滚动与长路径省略方式，沿用现有对话框的视觉即可。
- 覆盖确认框复用现有 modal 还是新建一个轻量提示。

## 9. 评审决议

1. **新建与追加的入口**：两个独立动作。「压缩」始终新建；「添加」只在当前归档可写时出现。拖放时，已有归档且拖入内容不含受支持压缩包 → 追加；其余 → 新建。RAR / 单文件流上拖入普通文件 → 尝试追加并明确报「此格式不支持追加」，不静默改为新建。
2. **追加的编码**：`CreateRequest.encoding` 沿用当前列表的编码提示；旧条目解码后统一以 UTF-8 写入；完成后清除编码覆盖并重新列出。
3. **无法往返的旧条目**：v1 只保证普通文件与目录；链接、特殊条目、注释、extra field、xattr 不保留。对话框展示此限制；解压失败即中止，不产生半成品。
4. **冲突判定**：按第 5.2.1 节的「新源优先 + 前缀感知」规则；文件与目录类型冲突时删除旧子树，避免自相矛盾。
5. **覆盖确认**：`CreateRequest.overwrite` 由 UI 确认后置真；`run_create` 在 `!overwrite && output.exists()` 时返回 `OutputExists`；追加模式跳过该检查。替换前的最终检查若发现目标被并发新建，仍按 `overwrite` 决定覆盖或失败。
6. **追加限额**：不用 `run_extract` 的固定默认限额；直接调用 `zex_core::extract`，按旧 listing 与新计划推导 `Limits`（至少为默认值）。超限映射为 `CreateError::LimitExceeded`。
7. **完成后的状态**：追加后立即重列当前归档；新建后不自动打开，完成面板提供「打开压缩包」与「打开所在文件夹」。
8. **ZIP 时间**：writer 接收 `MtimeKind`。旧 ZIP 的 `WallClock` 原样写回；源文件的 `Unix` 时间转换为本地墙钟后写入；本地偏移不可得时回退 UTC。TAR.GZ / 7z 按 Unix 时间写入。
