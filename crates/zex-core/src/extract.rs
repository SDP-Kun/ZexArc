//! 解压管线。
//!
//! [`extract`] 把 [`ArchiveReader`] 中的条目流式写入目标目录，并在过程中执行
//! 资源限额、冲突策略与取消检查。
//!
//! 回滚以「一次运行」为单位：全部条目成功写入后才统一提交覆盖。提交开始前的
//! 任何失败（含用户取消）都会删除本次新建的文件、目录与临时文件，运行前已存在
//! 的文件保持字节级不变。提交阶段逐个 rename，若在提交中途失败，已经替换的
//! 文件无法回滚，可能留下部分更新、部分未更新的状态——这是尽力而为的保证，
//! 不承诺跨文件的原子性。

use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::encoding::EncodingHint;
use crate::entry::Entry;
use crate::error::{ArchiveError, ErrorKind};
use crate::limits::Limits;
use crate::progress::{CancelToken, ProgressSink};
use crate::reader::{ArchiveReader, EntrySink, SinkWriter};

/// 每写入这么多字节上报一次进度并检查取消。
const PROGRESS_CHUNK: u64 = 64 * 1024;

/// 覆盖写入时临时文件名的进程内序号，避免同进程内重名。
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Windows `MAX_PATH` 不含结尾 NUL 的字符数上限。
#[cfg(windows)]
const MAX_PATH_CHARS: usize = 259;

/// 目标路径已存在时的处理策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// 覆盖已有文件。
    Overwrite,
    /// 跳过该条目，保留已有文件。
    Skip,
    /// 写入 `name (n).ext`，`n` 从 1 开始递增到第一个空闲名字。
    Rename,
}

/// 解包选项。
#[derive(Clone)]
pub struct ExtractOptions {
    /// 解包目标目录；不要求已存在。
    pub dest: PathBuf,
    /// 目标已存在时的处理策略。
    pub conflict: ConflictPolicy,
    /// 解密加密条目用的密码；`None` 或空字符串表示未提供。
    ///
    /// [`extract`] 在开始读取前把它交给 [`ArchiveReader::set_password`]。
    /// 安全约束：密码只在内存中传递，绝不持久化、不写日志、不放进
    /// [`ArchiveError::detail`]（`detail` 会进 stderr 日志）。
    pub password: Option<String>,
    /// 解包过程中的资源限额。
    pub limits: Limits,
    /// 是否保留修改时间。
    ///
    /// P0 接受但忽略此字段：`filetime` 依赖尚未引入，时间戳恢复留待 P1
    /// 与 TAR 权限位一并实现。
    pub preserve_mtime: bool,
    /// 文件名编码覆盖，缺省 [`EncodingHint::Auto`]。
    ///
    /// 文件名在读取器 `open` 时解码并缓存，[`extract`] 写盘用的条目名来自
    /// 调用方传入的 `entries`；要让「列表与解压的文件名一致」，调用方必须
    /// 用同一个 hint 打开 reader（如 `service::open_reader_with_encoding`）
    /// 再传入 [`Self::encoding`]，否则强制编码下列表与解压会用到两套解码
    /// 结果，表现为「列表看着对、解压出来还是乱码」或条目找不到。
    pub encoding: EncodingHint,
}

/// 手写 `Debug`：密码一律脱敏，任何日志 / 断言输出都不含明文。
impl std::fmt::Debug for ExtractOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtractOptions")
            .field("dest", &self.dest)
            .field("conflict", &self.conflict)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("limits", &self.limits)
            .field("preserve_mtime", &self.preserve_mtime)
            .field("encoding", &self.encoding)
            .finish()
    }
}

/// 解包结果统计。
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct ExtractReport {
    /// 写入的条目数；目录条目也计入。
    pub written: usize,
    /// 因冲突策略 [`ConflictPolicy::Skip`] 跳过的条目数。
    pub skipped: usize,
    /// 实际写出的解压后字节数；目录条目不计数。
    pub bytes: u64,
    /// 因 [`ConflictPolicy::Rename`] 改名的 `(归档内路径, 新文件名)` 列表。
    pub renamed: Vec<(String, String)>,
}

/// 把 `entries` 解包到 `opts.dest`。
///
/// 每个条目开始时检查取消信号与限额；文件内容按 64 KiB 分块上报进度并再次
/// 检查取消。任一步失败都会逆序删除本次运行新建的文件，再逆序删除本次新建的
/// 目录，因此失败后目标目录不会留下半成品。运行前已存在的文件不会被删除；
/// 覆盖已有文件时先写临时文件，全部条目成功后才统一替换目标，提交前失败时
/// 所有原文件保持不变。全部成功后调用 [`ProgressSink::on_done`]。
pub fn extract(
    reader: &mut dyn ArchiveReader,
    entries: &[Entry],
    opts: &ExtractOptions,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<ExtractReport, ArchiveError> {
    let mut state = RunState::new();
    match run(reader, entries, opts, progress, cancel, &mut state) {
        Ok(()) => {
            progress.on_done();
            Ok(state.report)
        }
        Err(error) => {
            state.cleanup();
            Err(error)
        }
    }
}

/// 本次运行的回滚记录与结果统计。
struct RunState {
    report: ExtractReport,
    /// 本次新建的文件，按创建顺序记录。
    created_files: Vec<PathBuf>,
    /// 本次新建的目录，按创建顺序记录。
    created_dirs: Vec<PathBuf>,
    /// 已写好、等待提交阶段统一替换目标的临时文件。
    pending_replacements: Vec<PendingReplace>,
}

impl RunState {
    fn new() -> Self {
        Self {
            report: ExtractReport::default(),
            created_files: Vec::new(),
            created_dirs: Vec::new(),
            pending_replacements: Vec::new(),
        }
    }

    /// 回滚本次运行：先删文件（逆序），再删目录（逆序）。
    ///
    /// 只处理 `created_*` 中记录的新建路径，绝不触碰运行前已存在的内容。
    fn cleanup(&mut self) {
        while let Some(path) = self.created_files.pop() {
            let _ = std::fs::remove_file(path);
        }
        while let Some(path) = self.created_dirs.pop() {
            let _ = std::fs::remove_dir(path);
        }
    }
}

fn run(
    reader: &mut dyn ArchiveReader,
    entries: &[Entry],
    opts: &ExtractOptions,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
    state: &mut RunState,
) -> Result<(), ArchiveError> {
    // 空选择没有任何工作可做，也无需扫描 / 解码归档。
    if entries.is_empty() {
        return Ok(());
    }

    // 把解密密码交给读取器；`read_entry` 与 `stream_entries` 共用同一份密码。
    // 密码只在内存中传递，不进入任何错误 detail / 日志。
    reader.set_password(opts.password.as_deref());

    let mut pipeline = PipelineSink::new(entries, opts, progress, cancel, state);
    // 流式读取器按归档顺序回调，只有调用方请求的顺序与归档顺序一致（请求项是
    // 完整列表的按序子序列）时才能保持旧的可观察顺序（改名记录、进度事件）。
    // 顺序不一致时回退到逐条路径，行为与旧实现完全相同。
    let stream_in_order = reader.supports_stream_entries()
        && reader
            .entries()
            .is_ok_and(|listing| is_subsequence(entries, &listing));
    if stream_in_order {
        // 顺序流格式：一次扫描 / 解码，条目顺序由读取器保证。
        reader.stream_entries(&mut pipeline, cancel)?;
    } else {
        // 随机访问格式与自定义 reader：按调用方给出的条目与顺序逐条读取。
        for entry in entries {
            pipeline.begin_entry(entry)?;
            if pipeline.needs_content() {
                let mut writer = SinkWriter::new(&mut pipeline);
                let read_result = reader.read_entry(&entry.path, &mut writer);
                let write_result = writer.finish();
                drop(writer);
                // sink 错误（取消 / 限额 / 磁盘）优先于读取器包装出的错误。
                write_result?;
                read_result?;
            }
            pipeline.end_entry()?;
        }
    }
    pipeline.finish()
}

/// 判断 `requested` 是否是 `archive` 的按序子序列（只比较路径，重复项按出现次数）。
fn is_subsequence(requested: &[Entry], archive: &[Entry]) -> bool {
    let mut candidates = archive.iter();
    for wanted in requested {
        loop {
            match candidates.next() {
                Some(candidate) if candidate.path == wanted.path => break,
                Some(_) => {}
                None => return false,
            }
        }
    }
    true
}

/// 解压管线：把 [`EntrySink`] 回调转换为目录创建、冲突处理、文件写入与回滚记录。
///
/// `selection` 记录调用方请求的条目及次数；流式读取器会经过归档中的全部条目，
/// 未请求的条目在这里被跳过（读取器可先通过 [`EntrySink::wants_entry`] 避免
/// 读取数据）。
struct PipelineSink<'a> {
    opts: &'a ExtractOptions,
    progress: &'a dyn ProgressSink,
    cancel: &'a CancelToken,
    state: &'a mut RunState,
    /// 归档内路径 → 仍需处理的次数。
    selection: HashMap<String, usize>,
    /// 调用方请求顺序，用于报告未找到的条目。
    selection_order: Vec<String>,
    /// 已经处理过的路径。同名条目只解压第一个：旧实现按路径查找，重复名称
    /// 总是解析到首个条目；流式读取器会顺序经过每一个同名条目，必须在这里
    /// 去重，否则 Overwrite 会让后一个（可能是恶意的）内容覆盖前一个。
    seen: HashSet<String>,
    active: ActiveEntry<'a>,
}

/// 当前条目的处理状态。
enum ActiveEntry<'a> {
    /// 没有正在处理的条目。
    Idle,
    /// 已创建的目录条目，不再有数据。
    Directory,
    /// 未请求或按冲突策略跳过的条目，忽略后续数据。
    Skipped,
    /// 正在写入的文件。
    File(ActiveFile<'a>),
}

/// 正在写入的文件及其收尾信息。
struct ActiveFile<'a> {
    writer: EntryWriter<'a>,
    /// 覆盖已有文件时的临时文件路径；提交阶段用它替换目标。
    temp: Option<PathBuf>,
    /// 最终目标路径。
    target: PathBuf,
    /// 归档内路径，用于错误定位。
    entry: String,
}

impl<'a> PipelineSink<'a> {
    fn new(
        entries: &[Entry],
        opts: &'a ExtractOptions,
        progress: &'a dyn ProgressSink,
        cancel: &'a CancelToken,
        state: &'a mut RunState,
    ) -> Self {
        let mut selection = HashMap::with_capacity(entries.len());
        let mut selection_order = Vec::with_capacity(entries.len());
        for entry in entries {
            let path = entry.path.as_str().to_owned();
            *selection.entry(path.clone()).or_insert(0) += 1;
            selection_order.push(path);
        }
        Self {
            opts,
            progress,
            cancel,
            state,
            selection,
            selection_order,
            seen: HashSet::new(),
            active: ActiveEntry::Idle,
        }
    }

    /// 当前条目是否有数据需要读取。
    fn needs_content(&self) -> bool {
        matches!(self.active, ActiveEntry::File(_))
    }

    /// 提交阶段：检查取消与未找到的条目，然后统一替换覆盖目标。
    fn finish(&mut self) -> Result<(), ArchiveError> {
        // 提交开始前再检查一次取消，避免用户已取消却仍替换原文件。
        self.cancel.check()?;
        let missing = self.selection_order.iter().find(|path| {
            self.selection
                .get(path.as_str())
                .is_some_and(|&remaining| remaining > 0)
        });
        if let Some(path) = missing {
            return Err(
                ArchiveError::new(ErrorKind::Corrupt, "entry not found").with_entry(path.clone())
            );
        }
        commit_replacements(self.state)
    }
}

impl EntrySink for PipelineSink<'_> {
    fn begin_entry(&mut self, entry: &Entry) -> Result<(), ArchiveError> {
        let path = entry.path.as_str();
        if self.seen.contains(path) {
            // 同名条目的后续出现一律跳过；首个条目已经写过目标。
            self.active = ActiveEntry::Skipped;
            return Ok(());
        }
        let selected = match self.selection.get_mut(path) {
            Some(remaining) if *remaining > 0 => {
                // 调用方列表可能重复包含同一路径；首个出现即满足全部同名请求。
                *remaining = 0;
                true
            }
            _ => false,
        };
        if !selected {
            self.active = ActiveEntry::Skipped;
            return Ok(());
        }
        self.seen.insert(path.to_owned());

        self.cancel.check()?;
        self.opts
            .limits
            .check_entry(
                self.state.report.written + self.state.report.skipped,
                self.state.report.bytes,
                entry.size,
                entry.compressed,
            )
            .map_err(|error| error.with_entry(entry.path.as_str()))?;
        self.progress.on_entry(entry.path.as_str());

        let target = allow_long_path(entry.path.to_native(&self.opts.dest));

        if entry.is_dir {
            create_dir_all_tracked(&target, &mut self.state.created_dirs)
                .map_err(|error| io_error(error, entry.path.as_str()))?;
            self.state.report.written += 1;
            self.active = ActiveEntry::Directory;
            return Ok(());
        }

        let Some(target) =
            resolve_conflict(target, self.opts.conflict, entry, &mut self.state.report)
        else {
            self.active = ActiveEntry::Skipped;
            return Ok(());
        };

        if let Some(parent) = target.path.parent() {
            create_dir_all_tracked(parent, &mut self.state.created_dirs)
                .map_err(|error| io_error(error, entry.path.as_str()))?;
        }

        // 覆盖已有文件时写入同目录临时文件，全部条目成功后再统一替换；
        // 提交前失败时原文件保持字节级不变。目标原本不存在则直接写入最终路径。
        let (write_path, file) = if target.replace_existing {
            let parent = target.path.parent().unwrap_or_else(|| Path::new(""));
            let (temp_path, file) =
                create_temp_file(parent).map_err(|error| io_error(error, entry.path.as_str()))?;
            self.state.created_files.push(temp_path.clone());
            (temp_path, file)
        } else {
            let existed = target.path.exists();
            let file =
                File::create(&target.path).map_err(|error| io_error(error, entry.path.as_str()))?;
            if !existed {
                self.state.created_files.push(target.path.clone());
            }
            (target.path.clone(), file)
        };

        // 头部声明的大小只作早期过滤；真正可信的是实际写出的字节数，因此把
        // 本次运行的剩余预算交给写入器逐块核对。
        let run_remaining = self
            .opts
            .limits
            .max_total_bytes
            .saturating_sub(self.state.report.bytes);
        // 单条目上限按压缩大小推导，对所有带压缩大小的条目生效，而不只是
        // `size == None` 的条目：gzip 多成员流的 ISIZE 只描述最后一个成员，
        // 由它推出的声明大小在完整解码前并不可信。诚实归档不会触发这条上限
        // （声明值已通过同一 max_ratio 检查，实际字节数不超过声明值），
        // 伪造声明值的归档则被它拦住。
        let entry_cap = entry_byte_cap(entry.compressed, self.opts.limits.max_ratio);
        let remaining = run_remaining.min(entry_cap);
        self.active = ActiveEntry::File(ActiveFile {
            writer: EntryWriter::new(file, self.progress, self.cancel, remaining),
            temp: target.replace_existing.then_some(write_path),
            target: target.path,
            entry: entry.path.as_str().to_owned(),
        });
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<(), ArchiveError> {
        let ActiveEntry::File(file) = &mut self.active else {
            return Ok(());
        };
        if let Err(error) = file.writer.write_all(data) {
            if file.writer.aborted {
                return Err(cancelled_error());
            }
            if file.writer.limit_hit {
                return Err(limit_error(&file.entry));
            }
            return Err(io_error(error, &file.entry));
        }
        Ok(())
    }

    fn end_entry(&mut self) -> Result<(), ArchiveError> {
        let ActiveEntry::File(file) = std::mem::replace(&mut self.active, ActiveEntry::Idle) else {
            return Ok(());
        };
        let ActiveFile {
            mut writer,
            temp,
            target,
            entry,
        } = file;

        if !writer.aborted && !writer.limit_hit {
            writer.report_pending();
        }
        let flush_result = writer.file.flush();
        let total = writer.total;
        let aborted = writer.aborted;
        let limit_hit = writer.limit_hit;
        self.state.report.bytes += total;

        if limit_hit {
            return Err(limit_error(&entry));
        }
        if aborted {
            return Err(cancelled_error());
        }
        flush_result.map_err(|error| io_error(error, &entry))?;

        if let Some(temp) = temp {
            self.state.pending_replacements.push(PendingReplace {
                temp,
                target,
                entry,
            });
        }

        self.state.report.written += 1;
        Ok(())
    }

    fn wants_entry(&self, entry: &Entry) -> bool {
        let path = entry.path.as_str();
        !self.seen.contains(path)
            && self
                .selection
                .get(path)
                .is_some_and(|&remaining| remaining > 0)
    }
}

/// 延迟到提交阶段执行的覆盖替换。
struct PendingReplace {
    /// 已写好内容的同目录临时文件。
    temp: PathBuf,
    /// 运行前已存在、等待被替换的目标。
    target: PathBuf,
    /// 关联的归档内路径，用于错误定位。
    entry: String,
}

/// 提交阶段：把所有覆盖写入的临时文件重命名到目标。
///
/// 只有全部条目都成功写入后才会执行。每次 rename 成功后立即从回滚记录中移除
/// 对应临时文件，避免清理阶段误删同名新文件。若某个 rename 失败，此前已完成的
/// 替换无法回滚，可能留下部分更新、部分未更新的状态；未提交的临时文件仍由
/// 回滚记录负责删除。
fn commit_replacements(state: &mut RunState) -> Result<(), ArchiveError> {
    for pending in std::mem::take(&mut state.pending_replacements) {
        std::fs::rename(&pending.temp, &pending.target)
            .map_err(|error| io_error(error, &pending.entry))?;
        if let Some(position) = state
            .created_files
            .iter()
            .position(|path| path == &pending.temp)
        {
            state.created_files.remove(position);
        }
    }
    Ok(())
}

/// 冲突处理后的写入目标。
struct ResolvedTarget {
    /// 最终要写入的路径。
    path: PathBuf,
    /// 目标原本存在且策略为覆盖：必须先写临时文件再替换。
    replace_existing: bool,
}

/// 按策略处理已存在的目标路径；返回 `None` 表示该条目被跳过。
fn resolve_conflict(
    target: PathBuf,
    policy: ConflictPolicy,
    entry: &Entry,
    report: &mut ExtractReport,
) -> Option<ResolvedTarget> {
    if !target.exists() {
        return Some(ResolvedTarget {
            path: target,
            replace_existing: false,
        });
    }

    match policy {
        ConflictPolicy::Overwrite => Some(ResolvedTarget {
            path: target,
            replace_existing: true,
        }),
        ConflictPolicy::Skip => {
            report.skipped += 1;
            None
        }
        ConflictPolicy::Rename => {
            let renamed = free_name(&target);
            let final_name = renamed
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            report
                .renamed
                .push((entry.path.as_str().to_string(), final_name));
            Some(ResolvedTarget {
                path: renamed,
                replace_existing: false,
            })
        }
    }
}

/// 在 `dir` 中创建唯一命名的临时文件。
///
/// 文件名形如 `.zex-tmp-<pid>-<counter>`；用 `create_new` 创建，若极少数情况下
/// 已被占用则递增序号重试，保证不会覆盖任何已有文件。
fn create_temp_file(dir: &Path) -> std::io::Result<(PathBuf, File)> {
    loop {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        // 临时文件名可能把 240–259 字符的父路径推过 259，逐次套用长路径处理。
        let path = allow_long_path(dir.join(format!(".zex-tmp-{}-{counter}", std::process::id())));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

/// 生成 `stem (n).ext`；没有扩展名时为 `stem (n)`，`n` 从 1 递增。
fn free_name(target: &Path) -> PathBuf {
    let stem = target
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = target
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned());
    let parent = target.parent().unwrap_or_else(|| Path::new(""));

    let mut n = 1u64;
    loop {
        let name = match &extension {
            Some(extension) => format!("{stem} ({n}).{extension}"),
            None => format!("{stem} ({n})"),
        };
        // 追加后缀可能让原本合法的路径越过 259 字符，因此对每个候选名
        // 重新套用长路径处理。
        let candidate = allow_long_path(parent.join(name));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// 逐级创建目录，并把本次新建的目录按创建顺序追加到 `created`。
fn create_dir_all_tracked(dir: &Path, created: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if dir.as_os_str().is_empty() || dir.is_dir() {
        return Ok(());
    }
    if dir.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "path exists and is not a directory",
        ));
    }
    if let Some(parent) = dir.parent() {
        create_dir_all_tracked(parent, created)?;
    }
    match std::fs::create_dir(dir) {
        Ok(()) => {
            created.push(dir.to_path_buf());
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

/// 流式写入口：累计进度、按块检查取消与实际字节预算。
struct EntryWriter<'a> {
    file: File,
    progress: &'a dyn ProgressSink,
    cancel: &'a CancelToken,
    /// 本条目可写出的剩余字节数（运行级上限减去此前累计字节）。
    remaining: u64,
    pending: u64,
    total: u64,
    aborted: bool,
    /// 实际字节数超出预算；读取器把写入错误包装后仍以本标志为准。
    limit_hit: bool,
}

impl<'a> EntryWriter<'a> {
    fn new(
        file: File,
        progress: &'a dyn ProgressSink,
        cancel: &'a CancelToken,
        remaining: u64,
    ) -> Self {
        Self {
            file,
            progress,
            cancel,
            remaining,
            pending: 0,
            total: 0,
            aborted: false,
            limit_hit: false,
        }
    }

    /// 上报累计字节，并据取消信号更新 `aborted`。
    fn report_pending(&mut self) {
        if self.pending > 0 {
            let pending = self.pending;
            self.pending = 0;
            self.progress.on_bytes(pending);
        }
        if self.cancel.is_cancelled() {
            self.aborted = true;
        }
    }
}

impl Write for EntryWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.aborted {
            // 必须用不可重试的错误：`write_all` 会忽略 `Interrupted` 并反复
            // 调用 `write`，而取消状态不会自行恢复，会造成死循环。
            return Err(std::io::Error::other("extract cancelled"));
        }
        if self.limit_hit {
            return Err(std::io::Error::other("extract limit exceeded"));
        }
        // 在落盘前核对预算，保证磁盘上实际写出的字节数永远不会越过上限，
        // 而不是等写完才发现头部声明的大小不可信。
        if self.total.saturating_add(buf.len() as u64) > self.remaining {
            self.limit_hit = true;
            return Err(std::io::Error::other("extract limit exceeded"));
        }
        let written = self.file.write(buf)?;
        self.total += written as u64;
        self.pending += written as u64;
        if self.pending >= PROGRESS_CHUNK {
            self.report_pending();
        }
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// 在 Windows 上为超过 `MAX_PATH` 的绝对路径加 `\\?\` 前缀。
///
/// 非 Windows 平台恒等返回。已带 `\\?\` 前缀的路径原样返回，因此可以安全地
/// 对同一路径重复调用；UNC 路径使用 `\\?\UNC\server\share` 形式。
/// `ArcPath` 已保证各段不含 `.` / `..`，因此 verbatim 前缀不会改变路径语义。
#[cfg(windows)]
pub fn allow_long_path(path: PathBuf) -> PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    // `\\?\`
    const VERBATIM_PREFIX: [u16; 4] = [92, 92, 63, 92];

    let absolute = std::path::absolute(&path).unwrap_or_else(|_| path.clone());
    let wide: Vec<u16> = absolute.as_os_str().encode_wide().collect();
    if wide.starts_with(&VERBATIM_PREFIX) {
        return path;
    }
    if wide.len() <= MAX_PATH_CHARS {
        return path;
    }

    let (prefix, rest) = match wide.as_slice() {
        // UNC：`\\server\share` 的 verbatim 形式是 `\\?\UNC\server\share`。
        [first, second, ..] if *first == u16::from(b'\\') && *second == u16::from(b'\\') => {
            (r"\\?\UNC\", &wide[2..])
        }
        _ => (r"\\?\", wide.as_slice()),
    };
    let mut verbatim: Vec<u16> = prefix.encode_utf16().collect();
    verbatim.extend(rest.iter().map(|&unit| {
        if unit == u16::from(b'/') {
            u16::from(b'\\')
        } else {
            unit
        }
    }));
    PathBuf::from(std::ffi::OsString::from_wide(&verbatim))
}

/// 非 Windows 平台不做长路径处理。
#[cfg(not(windows))]
pub fn allow_long_path(path: PathBuf) -> PathBuf {
    path
}

fn io_error(error: std::io::Error, entry: &str) -> ArchiveError {
    ArchiveError::new(ErrorKind::Io, error.to_string()).with_entry(entry)
}

fn cancelled_error() -> ArchiveError {
    ArchiveError::new(ErrorKind::Cancelled, "cancelled")
}

fn limit_error(entry: &str) -> ArchiveError {
    ArchiveError::new(
        ErrorKind::LimitExceeded,
        "decompressed bytes exceed the extraction budget",
    )
    .with_entry(entry)
}

/// 单个条目的实际字节上限：`floor(compressed × max_ratio)`。
///
/// 语义必须与 [`Limits::check_entry`] 的 `ratio > max_ratio` 比较对齐：
///
/// - `max_ratio` 为 NaN 或 `+∞` 时比较恒为假，`check_entry` 放行一切条目，
///   这里同样不设条目级上限（[`u64::MAX`]），交给运行级预算兜底。
/// - `max_ratio` 为负（含 `-∞`）时比较恒为真，`check_entry` 会拒绝一切带
///   压缩大小的条目。这里必须同样收紧为 0（fail-closed）：写入一个字节即
///   触发 [`ErrorKind::LimitExceeded`]。绝不能放行为无界上限——校验层拒绝
///   的条目若在写入层拿到无限预算，负 ratio 就从「全部拒绝」变成了「全部
///   放行」。负 ratio 优先于下面的「无参照」分支，保证负 ratio 永不产生
///   无界上限。
/// - 压缩大小缺失或为 0 时没有可推导的参照，返回 [`u64::MAX`]，上限完全
///   交给运行级预算。
/// - 正常路径按 `floor(compressed × max_ratio)` 计算；f64 → u64 的 `as`
///   转换对超范围正值饱和到 [`u64::MAX`]，不会回绕。
fn entry_byte_cap(compressed: Option<u64>, max_ratio: f64) -> u64 {
    if max_ratio.is_nan() || max_ratio == f64::INFINITY {
        return u64::MAX;
    }
    if max_ratio < 0.0 {
        return 0;
    }
    let Some(compressed) = compressed.filter(|&bytes| bytes > 0) else {
        return u64::MAX;
    };
    let cap = compressed as f64 * max_ratio;
    cap as u64
}

#[cfg(test)]
mod entry_cap_tests {
    use super::entry_byte_cap;

    #[test]
    fn entry_cap_is_floor_of_compressed_times_ratio() {
        assert_eq!(entry_byte_cap(Some(1000), 2.5), 2500);
        // 向下取整：3 × 0.5 = 1.5 → 1。
        assert_eq!(entry_byte_cap(Some(3), 0.5), 1);
    }

    #[test]
    fn entry_cap_without_compressed_size_is_unbounded() {
        // 没有参照可推导，完全交给运行级预算兜底。
        assert_eq!(entry_byte_cap(None, 2.5), u64::MAX);
    }

    #[test]
    fn entry_cap_with_zero_compressed_size_is_unbounded() {
        assert_eq!(entry_byte_cap(Some(0), 2.5), u64::MAX);
    }

    #[test]
    fn entry_cap_saturates_instead_of_wrapping_on_overflow() {
        // 2^63 × 4 = 2^65，远超 u64::MAX：`as` 转换必须饱和，不能回绕成小值。
        assert_eq!(entry_byte_cap(Some(1 << 63), 4.0), u64::MAX);
        assert_eq!(entry_byte_cap(Some(u64::MAX), f64::MAX), u64::MAX);
    }

    #[test]
    fn entry_cap_with_nan_ratio_is_unbounded() {
        // 与 check_entry 的 `ratio > NaN` 恒假一致：NaN 不设条目级上限。
        assert_eq!(entry_byte_cap(Some(1000), f64::NAN), u64::MAX);
    }

    #[test]
    fn entry_cap_with_negative_ratio_is_closed() {
        // check_entry 对负 max_ratio 拒绝一切条目，写入侧必须同样 fail-closed。
        assert_eq!(entry_byte_cap(Some(1000), -1.0), 0);
        assert_eq!(entry_byte_cap(Some(1000), f64::NEG_INFINITY), 0);
        assert_eq!(entry_byte_cap(None, -1.0), 0);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::allow_long_path;
    use std::path::PathBuf;

    #[test]
    fn long_path_rename_target_is_verbatim() {
        let target = format!(r"C:\work\{}\a (1).txt", "d".repeat(280));
        let prefixed = allow_long_path(PathBuf::from(&target));
        assert_eq!(prefixed.to_string_lossy(), format!(r"\\?\{target}"));
    }

    #[test]
    fn long_path_helper_is_idempotent_for_verbatim_paths() {
        let original = format!(r"\\?\C:\{}", "d".repeat(300));
        let prefixed = allow_long_path(PathBuf::from(&original));
        assert_eq!(prefixed.to_string_lossy(), original);
    }

    #[test]
    fn long_path_helper_uses_unc_form() {
        let rest = "d".repeat(300);
        let original = format!(r"\\server\share\{rest}");
        let prefixed = allow_long_path(PathBuf::from(&original));
        assert_eq!(
            prefixed.to_string_lossy(),
            format!(r"\\?\UNC\server\share\{rest}")
        );
    }
}
