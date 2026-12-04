//! Tauri 命令层：DTO、进度事件与取消。
//!
//! Rust 侧只返回机器可读错误（[`ArchiveErrorDto`]）；[`ArchiveError::detail`]
//! 仅写入 stderr 供日志排查，不进入前端。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Manager};
use zex_core::encoding::EncodingHint;
use zex_core::error::{ArchiveError, ErrorKind};
use zex_core::extract::{allow_long_path, extract, ConflictPolicy, ExtractOptions, ExtractReport};
use zex_core::limits::Limits;
use zex_core::path::ArcPath;
use zex_core::progress::{CancelToken, ProgressSink};
use zex_core::Entry;

use crate::service::{self, ArchiveListing};

/// 解压进度事件名。
const EVENT_PROGRESS: &str = "extract://progress";

/// 常规进度事件的最小发送间隔；开始与结束事件不受节流限制。
const PROGRESS_INTERVAL: Duration = Duration::from_millis(33);

/// 打开请求事件名，与前端 `OPEN_REQUEST_EVENT` 一致。
///
/// 只用于第二次启动：首个实例的命令行参数由前端启动时用
/// [`take_startup_path`] 主动取走，同一条路径不会既走事件又走启动取用。
pub const EVENT_OPEN_REQUEST: &str = "zex://open-request";

/// 应用全局状态。
#[derive(Default)]
pub struct AppState {
    /// 正在运行的解压任务的（任务 id, 取消令牌）；空闲时为 `None`。
    pub cancel: Mutex<Option<(u64, CancelToken)>>,
    /// 首个实例从命令行收到的待打开归档；前端取走一次后清空。
    pub pending_open: Mutex<Option<String>>,
}

impl AppState {
    /// 取出取消令牌槽；锁中毒时复用内部值，保证取消始终可用。
    fn cancel_slot(&self) -> MutexGuard<'_, Option<(u64, CancelToken)>> {
        self.cancel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 取出待打开路径槽；锁中毒时复用内部值，保证路径不丢。
    fn pending_open_slot(&self) -> MutexGuard<'_, Option<String>> {
        self.pending_open
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 仅当槽中仍是 `task_id` 对应的令牌时清空它。
    fn finish_task(&self, task_id: u64) {
        clear_cancel_if_current(&mut self.cancel_slot(), task_id);
    }
}

/// 仅当槽中仍是 `task_id` 对应的令牌时清空它。
///
/// 取消后立即重试会让旧任务与新任务短暂并存；旧任务结束时不能清掉新任务的
/// 令牌，否则用户无法取消新任务。
fn clear_cancel_if_current(slot: &mut Option<(u64, CancelToken)>, task_id: u64) {
    if slot
        .as_ref()
        .is_some_and(|(current, _)| *current == task_id)
    {
        *slot = None;
    }
}

/// 命令层错误：只含前端可消费的字段。
#[derive(Debug, Clone, serde::Serialize)]
pub struct ArchiveErrorDto {
    /// [`zex_core::ErrorKind`] 的变体名，前端用于 `errors.<kind>` 查文案。
    pub kind: String,
    /// 出错条目路径；无关联条目时为 `None`。
    pub entry: Option<String>,
}

impl From<ArchiveError> for ArchiveErrorDto {
    fn from(error: ArchiveError) -> Self {
        // detail 只写日志，不进 DTO。
        eprintln!("zex-arch: {error}");
        Self {
            kind: format!("{:?}", error.kind),
            entry: error.entry,
        }
    }
}

/// 解压进度事件，事件名 `extract://progress`。
#[derive(Debug, Clone, serde::Serialize)]
pub struct ProgressEvent {
    /// 已写出的解压字节数；完成时等于 `total`。
    pub done: u64,
    /// 全部条目的解压后字节总数。
    pub total: u64,
    /// 当前正在处理的条目路径；完成时为空串。
    pub current: String,
}

/// 界面可选的冲突策略。
///
/// P0 只下发覆盖与跳过；[`ConflictPolicy::Rename`] 保留在核心层。
#[derive(Debug, Clone, Copy, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictPolicyDto {
    /// 覆盖已有文件。
    #[default]
    Overwrite,
    /// 跳过已有文件。
    Skip,
}

impl From<ConflictPolicyDto> for ConflictPolicy {
    fn from(policy: ConflictPolicyDto) -> Self {
        match policy {
            ConflictPolicyDto::Overwrite => Self::Overwrite,
            ConflictPolicyDto::Skip => Self::Skip,
        }
    }
}

/// `extract_archive` 的参数。
#[derive(Clone, serde::Deserialize)]
pub struct ExtractRequest {
    /// 解压目标目录。
    pub dest: String,
    /// 目标已存在时的处理策略，缺省为覆盖。
    #[serde(default)]
    pub conflict: ConflictPolicyDto,
    /// 只解压这些条目；`None` 表示全量。
    ///
    /// 不带结尾 `/` 的选择只做文件精确匹配；带结尾 `/` 的选择按目录处理，
    /// 匹配目录条目自身及其 `<path>/` 下的全部子项。结尾 `/` 是区分同名
    /// 文件与目录的唯一依据。
    #[serde(default)]
    pub entries: Option<Vec<String>>,
    /// 解密密码；`None` 或空串表示未提供。
    ///
    /// 密码只在内存中传递给解密器：不持久化、不写日志、不进错误 detail。
    #[serde(default)]
    pub password: Option<String>,
    /// 文件名编码覆盖标识；`None` 或 `"auto"` 表示自动探测。
    ///
    /// 取值同 [`service::parse_encoding_slug`]：`"utf-8"` / `"gbk"` /
    /// `"big5"` / `"shift-jis"` / `"cp437"`。列表与解压使用同一覆盖，
    /// 保证落盘文件名与列表一致。
    #[serde(default)]
    pub encoding: Option<String>,
    /// 前端生成的任务 id；取消时用它匹配，防止迟到的取消命中新任务。
    #[serde(default)]
    pub task_id: u64,
}

/// 手写 `Debug`：密码一律脱敏，任何日志 / 断言输出都不含明文。
impl std::fmt::Debug for ExtractRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtractRequest")
            .field("dest", &self.dest)
            .field("conflict", &self.conflict)
            .field("entries", &self.entries)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("encoding", &self.encoding)
            .field("task_id", &self.task_id)
            .finish()
    }
}

/// 列出归档条目。
///
/// `password` 用于解密头加密（7z `-mhe` / RAR `-hp`）归档；内容加密的归档
/// 不带密码也能列出条目。`encoding` 是文件名编码覆盖标识（`None` / `"auto"`
/// 表示自动探测，见 [`service::parse_encoding_slug`]）；
/// [`ArchiveListing::encoding`] 报告实际使用的编码，便于 UI 回显。
#[tauri::command]
pub fn list_entries(
    path: String,
    password: Option<String>,
    encoding: Option<String>,
) -> Result<ArchiveListing, ArchiveErrorDto> {
    let hint = service::parse_encoding_slug(encoding.as_deref()).map_err(ArchiveErrorDto::from)?;
    service::list_with_encoding(Path::new(&path), password.as_deref(), hint)
        .map_err(ArchiveErrorDto::from)
}

/// 解压归档到 `request.dest`，期间通过 `extract://progress` 推送进度。
#[tauri::command]
pub async fn extract_archive(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
    request: ExtractRequest,
) -> Result<ExtractReport, ArchiveErrorDto> {
    let cancel = CancelToken::new();
    let task_id = request.task_id;
    *state.cancel_slot() = Some((task_id, cancel.clone()));

    let task = tauri::async_runtime::spawn_blocking(move || {
        run_extract(&app, Path::new(&path), &request, &cancel)
    })
    .await;

    // 无论成功、失败还是取消，任务结束后只清空属于自己的令牌。
    state.finish_task(task_id);

    match task {
        Ok(result) => result.map_err(ArchiveErrorDto::from),
        Err(error) => {
            eprintln!("zex-arch: extract task failed: {error}");
            Err(ArchiveErrorDto {
                kind: "Io".to_owned(),
                entry: None,
            })
        }
    }
}

/// 取消指定解压任务；task id 不匹配时无副作用。
#[tauri::command]
pub fn cancel_extract(state: tauri::State<'_, AppState>, task_id: u64) -> Result<(), String> {
    cancel_task(&mut state.cancel_slot(), task_id);
    Ok(())
}

/// 只把路径记进槽里，不通知前端。
///
/// 首个实例在 `setup` 里用它：此时前端还没订阅事件，发了也会丢；前端启动后
/// 用 [`take_startup_path`] 主动取走。
pub fn remember_startup_path(app: &AppHandle, path: String) {
    let state = app.state::<AppState>();
    *state.pending_open_slot() = Some(path);
}

/// 记录并通知前端；用于第二个实例转发过来的路径。
///
/// 回调在 Tauri 的运行时上下文里执行，前端此时已经订阅过事件。事件发送失败
/// 不影响正确性：路径仍留在槽里，下次 [`take_startup_path`] 还能取到。
pub fn set_pending_open(app: &AppHandle, path: String) {
    remember_startup_path(app, path.clone());
    if let Err(error) = app.emit(EVENT_OPEN_REQUEST, path) {
        eprintln!("zex-arch: failed to emit open request: {error}");
    }
}

/// 取走首个实例的启动路径；没有待打开归档时返回 `None`。
///
/// 取走即清空：同一路径不会在刷新或重新挂载界面后被执行第二次。
#[tauri::command]
pub fn take_startup_path(state: tauri::State<'_, AppState>) -> Option<String> {
    state.pending_open_slot().take()
}

/// 仅当槽中的任务 id 匹配时取出令牌并取消。
///
/// 迟到的取消不能命中已经开始的新任务，因此 id 必须精确匹配。
fn cancel_task(slot: &mut Option<(u64, CancelToken)>, task_id: u64) -> bool {
    if slot
        .as_ref()
        .is_some_and(|(current, _)| *current == task_id)
    {
        if let Some((_, token)) = slot.take() {
            token.cancel();
        }
        return true;
    }
    false
}

/// 在系统文件管理器中打开目录；仅接受已存在的目录。
#[tauri::command]
pub fn open_folder(path: String) -> Result<(), ArchiveErrorDto> {
    let dir = Path::new(&path);
    if !dir.is_dir() {
        return Err(ArchiveErrorDto {
            kind: "Io".to_owned(),
            entry: Some(path),
        });
    }

    open_with_default_app(dir).map_err(|error| {
        eprintln!("zex-arch: failed to open folder {path}: {error}");
        io_error_dto(None)
    })
}

/// Windows 会通过默认处理器执行这些扩展名。
///
/// 前端 `openEntry.ts` 使用同一集合；后端列表是最终防线，新增项必须两边同步。
const EXECUTABLE_EXTENSIONS: &[&str] = &[
    "exe",
    "bat",
    "cmd",
    "com",
    "scr",
    "msi",
    "ps1",
    "vbs",
    "hta",
    "lnk",
    "js",
    "jse",
    "wsf",
    "wsh",
    "cpl",
    "msc",
    "pif",
    "application",
    "appref-ms",
    "reg",
    "vbe",
    "jar",
    "chm",
    "settingcontent-ms",
    "msix",
    "appx",
    "appxbundle",
    "msixbundle",
    "appinstaller",
];

/// 扩展名是否属于需要用户确认的可执行类型。
///
/// 只看最后一段扩展名，大小写不敏感；尾部的空格和点会被忽略，防止
/// `setup.exe.` / `setup.exe ` 这类名字绕过检查。
fn is_executable_name(name: &str) -> bool {
    let file_name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let trimmed = file_name.trim_end_matches([' ', '.']);
    let Some((_, extension)) = trimmed.rsplit_once('.') else {
        return false;
    };

    EXECUTABLE_EXTENSIONS
        .iter()
        .any(|candidate| extension.eq_ignore_ascii_case(candidate))
}

/// 未确认的可执行条目必须在任何临时目录创建 / 解压之前拒绝。
fn ensure_entry_execution(entry: &str, allow_execute: bool) -> Result<(), ArchiveError> {
    if is_executable_name(entry) && !allow_execute {
        return Err(ArchiveError::new(
            ErrorKind::Unsupported,
            "executable entry requires confirmation",
        )
        .with_entry(entry));
    }
    Ok(())
}

/// 解压单条到应用缓存下的唯一临时目录，再用系统默认程序打开。
///
/// 目标目录形如 `<app_cache_dir>/open/<时间戳>-<pid>-<计数器>/`；每次调用都
/// 使用新目录，互不覆盖。缓存目录只在启动时清理超过 24 小时的旧目录。
/// `allow_execute` 只在用户于确认框中选择运行后为 `true`；可执行条目
/// 在任何其他情况下都会被拒绝，且不会创建临时目录或读取归档。
#[tauri::command]
pub async fn open_entry(
    app: AppHandle,
    archive: String,
    entry: String,
    allow_execute: bool,
    password: Option<String>,
    encoding: Option<String>,
) -> Result<(), ArchiveErrorDto> {
    ensure_entry_execution(&entry, allow_execute).map_err(ArchiveErrorDto::from)?;
    let hint = service::parse_encoding_slug(encoding.as_deref()).map_err(ArchiveErrorDto::from)?;

    let cache = app.path().app_cache_dir().map_err(|error| {
        eprintln!("zex-arch: failed to resolve cache dir: {error}");
        io_error_dto(None)
    })?;
    let dest = create_unique_open_dir(&cache.join(OPEN_DIR)).map_err(|error| {
        eprintln!("zex-arch: failed to create temp dir: {error}");
        io_error_dto(None)
    })?;
    let task_dest = dest.clone();

    let extracted = tauri::async_runtime::spawn_blocking(move || {
        extract_entry_to(
            Path::new(&archive),
            &entry,
            &task_dest,
            ConflictPolicy::Overwrite,
            password,
            hint,
        )
    })
    .await;
    let path = match extracted {
        Ok(Ok(path)) => path,
        Ok(Err(error)) => {
            let _ = fs::remove_dir_all(&dest);
            return Err(ArchiveErrorDto::from(error));
        }
        Err(error) => {
            let _ = fs::remove_dir_all(&dest);
            eprintln!("zex-arch: open entry task failed: {error}");
            return Err(io_error_dto(None));
        }
    };

    let resolved = match resolve_openable(&path.display().to_string()) {
        Ok(resolved) => resolved,
        Err(error) => {
            let _ = fs::remove_dir_all(&dest);
            return Err(error);
        }
    };
    open_existing_file(&resolved)
}

/// 解压单条到用户指定目录，返回落盘路径；打开动作由前端调用 `open_path`。
#[tauri::command]
pub async fn open_entry_in(
    archive: String,
    entry: String,
    dest: String,
    password: Option<String>,
    encoding: Option<String>,
) -> Result<String, ArchiveErrorDto> {
    let dest_path = PathBuf::from(&dest);
    if !dest_path.is_absolute() {
        return Err(ArchiveErrorDto {
            kind: "Io".to_owned(),
            entry: Some(dest),
        });
    }
    let hint = service::parse_encoding_slug(encoding.as_deref()).map_err(ArchiveErrorDto::from)?;

    let extracted = tauri::async_runtime::spawn_blocking(move || {
        // 目标已存在时改名，绝不覆盖用户目录中的现有文件。
        extract_entry_to(
            Path::new(&archive),
            &entry,
            &dest_path,
            ConflictPolicy::Rename,
            password,
            hint,
        )
    })
    .await;
    let path = match extracted {
        Ok(result) => result.map_err(ArchiveErrorDto::from)?,
        Err(error) => {
            eprintln!("zex-arch: open entry task failed: {error}");
            return Err(io_error_dto(None));
        }
    };

    Ok(allow_long_path(path).display().to_string())
}

/// 用系统默认程序打开一个已存在的文件；只接受绝对路径。
#[tauri::command]
pub fn open_path(path: String) -> Result<(), ArchiveErrorDto> {
    let resolved = resolve_openable(&path)?;
    open_existing_file(&resolved)
}

/// 用系统默认浏览器打开 https 链接；拒绝其他协议与空白字符。
#[tauri::command]
pub fn open_url(url: String) -> Result<(), ArchiveErrorDto> {
    if !is_https_url(&url) {
        return Err(ArchiveErrorDto {
            kind: "Io".to_owned(),
            entry: Some(url),
        });
    }

    open_with_default_app(Path::new(&url)).map_err(|error| {
        eprintln!("zex-arch: failed to open url {url}: {error}");
        io_error_dto(None)
    })
}

/// 只接受不含空白 / 控制字符的 `https://` 绝对链接。
fn is_https_url(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

/// 校验并返回可交给系统打开的文件路径。
///
/// 与 [`open_path`] 分离，避免在测试里真的启动外部程序；相对路径与目录
/// 都按 `Io` 拒绝，前端只需展示 `errors.Io`。
fn resolve_openable(path: &str) -> Result<PathBuf, ArchiveErrorDto> {
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(ArchiveErrorDto {
            kind: "Io".to_owned(),
            entry: Some(path.to_owned()),
        });
    }

    let candidate = allow_long_path(candidate.to_path_buf());
    if !candidate.is_file() {
        return Err(ArchiveErrorDto {
            kind: "Io".to_owned(),
            entry: Some(path.to_owned()),
        });
    }
    Ok(candidate)
}

/// 调用系统默认程序；路径始终作为单独参数传递，不拼接 shell 字符串。
fn open_existing_file(path: &Path) -> Result<(), ArchiveErrorDto> {
    open_with_default_app(path).map_err(|error| {
        eprintln!("zex-arch: failed to open {}: {error}", path.display());
        io_error_dto(None)
    })
}

fn io_error_dto(entry: Option<String>) -> ArchiveErrorDto {
    ArchiveErrorDto {
        kind: "Io".to_owned(),
        entry,
    }
}

/// 调用各平台默认的文件管理器 / 文件关联程序。
#[cfg(target_os = "windows")]
fn open_with_default_app(path: &Path) -> std::io::Result<()> {
    // explorer 对目录打开资源管理器，对文件使用默认关联程序；参数不经过 shell。
    std::process::Command::new("explorer")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn open_with_default_app(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_with_default_app(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
}

/// 在阻塞线程中执行解压，进度经事件推送给前端。
fn run_extract(
    app: &AppHandle,
    path: &Path,
    request: &ExtractRequest,
    cancel: &CancelToken,
) -> Result<ExtractReport, ArchiveError> {
    // 列表与解压共用同一编码覆盖：否则解压阶段的读取器会用自己的解码结果
    // 匹配列表给出的条目名，轻则找不到条目，重则落盘乱码。
    let encoding = service::parse_encoding_slug(request.encoding.as_deref())?;
    let listing = service::list_with_encoding(path, request.password.as_deref(), encoding)?;
    let entries = filter_entries(listing.entries, request.entries.as_deref())?;
    // 只累加已知大小：单文件压缩流等条目的 size 为 None。全部未知时 total
    // 保持 0，前端据此显示不确定进度条。
    let total = entries
        .iter()
        .filter_map(|entry| entry.size)
        .fold(0u64, u64::saturating_add);
    let progress = ProgressReporter::new(app.clone(), total);
    progress.emit(true);

    let options = ExtractOptions {
        dest: Path::new(&request.dest).to_path_buf(),
        conflict: request.conflict.into(),
        password: request.password.clone(),
        limits: Limits::default(),
        preserve_mtime: false,
        encoding,
    };
    extract_entries(path, entries, options, &progress, cancel)
}

/// 解压单条到 `dest`，返回实际落盘路径。
///
/// `Rename` 策略下目标已存在时会改名为 `name (n).ext`；返回值必须取
/// [`ExtractReport::renamed`] 中的真实文件名，不能假设还是原条目名。
///
/// 复用 [`service::list_with_encoding`] 过滤清单与
/// [`zex_core::extract::extract`] 写入管线，因此临时目录与常规解压共享同一套
/// 路径校验、限额与回滚逻辑。`encoding` 的语义同 [`run_extract`]：列表与
/// 解压共用同一覆盖。
fn extract_entry_to(
    archive: &Path,
    entry: &str,
    dest: &Path,
    conflict: ConflictPolicy,
    password: Option<String>,
    encoding: EncodingHint,
) -> Result<PathBuf, ArchiveError> {
    let arc_path = ArcPath::parse(entry)
        .map_err(|_| ArchiveError::new(ErrorKind::UnsafePath, "unsafe entry path"))?;
    let selection = [entry.to_owned()];
    let listing = service::list_with_encoding(archive, password.as_deref(), encoding)?;
    let entries = filter_entries(listing.entries, Some(&selection))?;

    let options = ExtractOptions {
        dest: dest.to_path_buf(),
        conflict,
        password,
        limits: Limits::default(),
        preserve_mtime: false,
        encoding,
    };
    let report = extract_entries(
        archive,
        entries,
        options,
        &zex_core::progress::NoopProgress,
        &CancelToken::new(),
    )?;

    let planned = arc_path.to_native(dest);
    let renamed = report
        .renamed
        .iter()
        .find(|(path, _)| path == arc_path.as_str())
        .map(|(_, name)| name);

    Ok(match renamed {
        Some(name) => planned
            .parent()
            .map(|parent| parent.join(name))
            .unwrap_or_else(|| PathBuf::from(name)),
        None => planned,
    })
}

/// 打开归档读取器并跑一次解压；全量与单条解压共用。
///
/// 读取器按 `options.encoding` 覆盖打开——解压阶段的条目查找 / 流式匹配与
/// 调用方列表必须用同一套解码结果，否则轻则找不到条目、重则落盘乱码。
fn extract_entries(
    path: &Path,
    entries: Vec<Entry>,
    options: ExtractOptions,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<ExtractReport, ArchiveError> {
    let mut reader =
        service::open_reader_with_encoding(path, options.password.as_deref(), options.encoding)?;

    extract(reader.as_mut(), &entries, &options, progress, cancel)
}

/// 应用缓存中的临时打开目录名。
const OPEN_DIR: &str = "open";

/// 启动清理的保留时长。
const OPEN_DIR_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// 临时打开目录的进程内计数器，避免同一纳秒内的两次调用重名。
static OPEN_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 以独占方式创建 `<base>/<时间戳>-<pid>-<计数器>`。
///
/// 先确保 `base` 存在，再对候选目录使用 `create_dir`；若极少数情况下
/// 重名（`AlreadyExists`）则换下一个计数器，绝不复用已有目录。
fn create_unique_open_dir(base: &Path) -> std::io::Result<PathBuf> {
    fs::create_dir_all(base)?;

    loop {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let counter = OPEN_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = base.join(format!("{nanos}-{}-{counter}", std::process::id()));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

/// 尽力删除超过 `max_age` 的临时打开目录；文件占用等错误直接忽略。
pub fn cleanup_old_open_dirs(base: &Path) {
    cleanup_open_dirs_older_than(base, OPEN_DIR_MAX_AGE);
}

fn cleanup_open_dirs_older_than(base: &Path, max_age: Duration) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    let now = SystemTime::now();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else {
            continue;
        };
        if is_stale(modified, now, max_age) {
            let _ = fs::remove_dir_all(path);
        }
    }
}

/// `modified` 是否已超过 `max_age`；“未来”时间按新鲜处理，绝不删除。
fn is_stale(modified: SystemTime, now: SystemTime, max_age: Duration) -> bool {
    now.duration_since(modified).is_ok_and(|age| age >= max_age)
}

/// 按请求的条目列表过滤归档清单。
///
/// `None` 保持全量。选择以结尾 `/` 区分类型：
/// - 不带 `/`：只匹配同路径的文件条目（`!is_dir`），不会展开同名目录；
/// - 带 `/`：匹配同路径的目录条目自身，以及 `<path>/` 下的全部子项；
///   同名文件条目不会被包含。
///
/// 过滤后为空时报 [`ErrorKind::Unsupported`]，detail 只用于日志。
fn filter_entries(
    entries: Vec<Entry>,
    selection: Option<&[String]>,
) -> Result<Vec<Entry>, ArchiveError> {
    let Some(selection) = selection else {
        return Ok(entries);
    };

    let selectors: Vec<(&str, bool)> = selection
        .iter()
        .filter_map(|selected| {
            let is_dir = selected.ends_with('/');
            let path = selected.trim_end_matches('/');
            if path.is_empty() {
                None
            } else {
                Some((path, is_dir))
            }
        })
        .collect();

    let filtered: Vec<Entry> = entries
        .into_iter()
        .filter(|entry| {
            let path = entry.path.as_str();
            selectors.iter().any(|&(selected, is_dir)| {
                if is_dir {
                    (entry.is_dir && path == selected) || is_descendant(path, selected)
                } else {
                    !entry.is_dir && path == selected
                }
            })
        })
        .collect();

    if filtered.is_empty() {
        return Err(ArchiveError::new(
            ErrorKind::Unsupported,
            "no matching entries",
        ));
    }

    Ok(filtered)
}

/// `path` 是否位于目录 `dir` 下（前缀必须止于 `/`，避免 `nest` 命中 `nesting`）。
fn is_descendant(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// 常规进度最多每 33 ms 推送一次；开始与结束事件必定发送。
struct ProgressReporter {
    app: AppHandle,
    total: u64,
    done: AtomicU64,
    current: Mutex<String>,
    last_emit: Mutex<Option<Instant>>,
}

impl ProgressReporter {
    fn new(app: AppHandle, total: u64) -> Self {
        Self {
            app,
            total,
            done: AtomicU64::new(0),
            current: Mutex::new(String::new()),
            last_emit: Mutex::new(None),
        }
    }

    /// 推送一次进度；`force` 为假时遵守 33 ms 节流。
    fn emit(&self, force: bool) {
        let now = Instant::now();
        let mut last_emit = self
            .last_emit
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !force && last_emit.is_some_and(|last| now.duration_since(last) < PROGRESS_INTERVAL) {
            return;
        }
        *last_emit = Some(now);
        drop(last_emit);

        let event = ProgressEvent {
            done: self.done.load(Ordering::Relaxed),
            total: self.total,
            current: self
                .current
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
        };
        if let Err(error) = self.app.emit(EVENT_PROGRESS, event) {
            eprintln!("zex-arch: failed to emit progress: {error}");
        }
    }

    /// 完成时补一次终态事件，确保进度条走到 100%。
    fn finish(&self) {
        self.done.store(self.total, Ordering::Relaxed);
        self.current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
        self.emit(true);
    }
}

impl ProgressSink for ProgressReporter {
    fn on_entry(&self, path: &str) {
        *self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = path.to_owned();
        self.emit(false);
    }

    fn on_bytes(&self, n: u64) {
        self.done.fetch_add(n, Ordering::Relaxed);
        self.emit(false);
    }

    fn on_done(&self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zex_core::encoding::{Encoding, EncodingHint};
    use zex_core::entry::MtimeKind;
    use zex_core::path::ArcPath;

    fn entry(path: &str, is_dir: bool) -> Entry {
        Entry {
            path: ArcPath::parse(path).unwrap(),
            size: Some(0),
            compressed: None,
            mtime: None,
            mtime_kind: MtimeKind::Unix,
            is_dir,
            encrypted: false,
        }
    }

    fn paths(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.path.as_str()).collect()
    }

    #[test]
    fn filter_without_a_selection_keeps_every_entry() {
        let all = vec![
            entry("readme.txt", false),
            entry("nested", true),
            entry("nested/a.txt", false),
        ];

        let filtered = filter_entries(all, None).unwrap();

        assert_eq!(paths(&filtered), ["readme.txt", "nested", "nested/a.txt"]);
    }

    #[test]
    fn filter_matches_files_exactly() {
        let all = vec![
            entry("a.txt", false),
            entry("ab.txt", false),
            entry("dir/a.txt", false),
            entry("dir", true),
        ];

        let selected = vec!["dir/a.txt".to_owned()];
        let filtered = filter_entries(all, Some(&selected)).unwrap();

        assert_eq!(paths(&filtered), ["dir/a.txt"]);
    }

    #[test]
    fn filter_matches_a_directory_and_all_of_its_children() {
        let all = vec![
            entry("nested", true),
            entry("nested/a.txt", false),
            entry("nested/deep/b.txt", false),
            entry("nesting/c.txt", false),
            entry("other.txt", false),
        ];

        let selected = vec!["nested/".to_owned()];
        let filtered = filter_entries(all, Some(&selected)).unwrap();

        assert_eq!(
            paths(&filtered),
            ["nested", "nested/a.txt", "nested/deep/b.txt"]
        );
    }

    #[test]
    fn filter_distinguishes_a_file_from_a_same_named_directory() {
        let all = vec![
            entry("docs", false),
            entry("docs", true),
            entry("docs/a.txt", false),
        ];

        let file_selection = vec!["docs".to_owned()];
        let files = filter_entries(all.clone(), Some(&file_selection)).unwrap();
        assert_eq!(paths(&files), ["docs"]);
        assert!(!files[0].is_dir);

        let directory_selection = vec!["docs/".to_owned()];
        let subtree = filter_entries(all, Some(&directory_selection)).unwrap();
        assert_eq!(paths(&subtree), ["docs", "docs/a.txt"]);
        assert!(subtree[0].is_dir);

        // 没有显式目录条目时，"docs/" 只匹配其子项，不会匹配同名文件。
        let implied = vec![entry("docs", false), entry("docs/a.txt", false)];
        let implied_files = filter_entries(implied.clone(), Some(&file_selection)).unwrap();
        assert_eq!(paths(&implied_files), ["docs"]);
        let implied_subtree = filter_entries(implied, Some(&directory_selection)).unwrap();
        assert_eq!(paths(&implied_subtree), ["docs/a.txt"]);
    }

    #[test]
    fn filter_does_not_expand_a_file_selection_into_a_directory() {
        let all = vec![entry("nested", true), entry("nested/a.txt", false)];

        let selected = vec!["nested".to_owned()];
        let error = filter_entries(all, Some(&selected)).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Unsupported);
        assert_eq!(error.detail, "no matching entries");
    }

    #[test]
    fn filter_treats_implied_directories_as_prefixes() {
        let all = vec![
            entry("nested/a.txt", false),
            entry("nested/deep/b.txt", false),
            entry("other.txt", false),
        ];

        let selected = vec!["nested/".to_owned()];
        let filtered = filter_entries(all, Some(&selected)).unwrap();

        assert_eq!(paths(&filtered), ["nested/a.txt", "nested/deep/b.txt"]);
    }

    #[test]
    fn filter_rejects_a_selection_with_no_matches() {
        let all = vec![entry("readme.txt", false), entry("nested/a.txt", false)];

        let selected = vec!["missing".to_owned()];
        let error = filter_entries(all, Some(&selected)).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Unsupported);
        assert!(error.entry.is_none());
        assert_eq!(error.detail, "no matching entries");
    }

    #[test]
    fn filter_rejects_an_empty_selection() {
        let all = vec![entry("readme.txt", false)];

        let selected: Vec<String> = Vec::new();
        let error = filter_entries(all, Some(&selected)).unwrap_err();

        assert_eq!(error.kind, ErrorKind::Unsupported);
        assert_eq!(error.detail, "no matching entries");
    }

    #[test]
    fn only_the_owning_task_clears_the_cancel_token() {
        let first = CancelToken::new();
        let mut slot = Some((1, first.clone()));
        clear_cancel_if_current(&mut slot, 1);
        assert!(slot.is_none());

        let second = CancelToken::new();
        let mut slot = Some((2, second.clone()));
        clear_cancel_if_current(&mut slot, 1);
        assert!(!second.is_cancelled());
        assert_eq!(slot.as_ref().map(|(id, _)| *id), Some(2));
    }

    #[test]
    fn open_folder_rejects_missing_directory_with_machine_readable_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing").display().to_string();

        let error = open_folder(missing.clone()).unwrap_err();

        assert_eq!(error.kind, "Io");
        assert_eq!(error.entry.as_deref(), Some(missing.as_str()));
    }

    /// 生成含两个文件的 ZIP，用于单条解压测试。
    fn write_two_file_zip(path: &Path) {
        use std::io::Write;

        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();

        zip.start_file("wanted.txt", options).unwrap();
        zip.write_all(b"wanted").unwrap();
        zip.start_file("nested/other.txt", options).unwrap();
        zip.write_all(b"other").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn unique_open_dirs_are_created_exclusively_and_do_not_collide() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().join("open");
        let mut dirs = Vec::new();

        for _ in 0..32 {
            let dir = create_unique_open_dir(&base).unwrap();
            assert!(dir.is_dir());
            dirs.push(dir);
        }

        dirs.sort();
        dirs.dedup();
        assert_eq!(dirs.len(), 32);
        assert!(dirs.iter().all(|dir| dir.parent() == Some(base.as_path())));
        assert!(dirs.iter().all(|dir| dir
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.contains('-'))));
    }

    #[test]
    fn openable_path_rejects_missing_and_relative_paths() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("missing.txt").display().to_string();

        let missing_error = resolve_openable(&missing).unwrap_err();
        assert_eq!(missing_error.kind, "Io");
        assert_eq!(missing_error.entry.as_deref(), Some(missing.as_str()));

        let relative_error = resolve_openable("notes.txt").unwrap_err();
        assert_eq!(relative_error.kind, "Io");
        assert_eq!(relative_error.entry.as_deref(), Some("notes.txt"));
    }

    #[test]
    fn openable_path_accepts_an_existing_absolute_file() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("notes.txt");
        fs::write(&file, b"hello").unwrap();

        let resolved = resolve_openable(&file.display().to_string()).unwrap();

        assert_eq!(resolved, file);
    }

    #[test]
    fn extract_entry_writes_only_the_requested_file() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("sample.zip");
        write_two_file_zip(&archive);
        let dest = create_unique_open_dir(&root.path().join("open")).unwrap();

        let extracted = extract_entry_to(
            &archive,
            "wanted.txt",
            &dest,
            ConflictPolicy::Overwrite,
            None,
            EncodingHint::Auto,
        )
        .unwrap();

        assert_eq!(extracted, dest.join("wanted.txt"));
        assert_eq!(fs::read_to_string(&extracted).unwrap(), "wanted");
        assert!(!dest.join("nested/other.txt").exists());
    }

    #[test]
    fn extract_entry_renames_instead_of_overwriting_an_existing_file() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("sample.zip");
        write_two_file_zip(&archive);
        let dest = root.path().join("chosen");
        fs::create_dir(&dest).unwrap();
        let existing = dest.join("wanted.txt");
        fs::write(&existing, b"original").unwrap();

        let extracted = extract_entry_to(
            &archive,
            "wanted.txt",
            &dest,
            ConflictPolicy::Rename,
            None,
            EncodingHint::Auto,
        )
        .unwrap();

        assert_ne!(extracted, existing);
        assert_eq!(fs::read_to_string(&extracted).unwrap(), "wanted");
        assert_eq!(fs::read_to_string(&existing).unwrap(), "original");
    }

    #[test]
    fn extract_entry_rejects_unsafe_archive_paths() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("sample.zip");
        write_two_file_zip(&archive);
        let dest = create_unique_open_dir(&root.path().join("open")).unwrap();

        let error = extract_entry_to(
            &archive,
            "../escape.txt",
            &dest,
            ConflictPolicy::Overwrite,
            None,
            EncodingHint::Auto,
        )
        .unwrap_err();

        assert_eq!(error.kind, ErrorKind::UnsafePath);
        assert!(!root.path().join("escape.txt").exists());
    }

    /// 仓库根目录下的编码覆盖夹具（重建见 `testdata/encoding/README.md`）。
    fn encoding_fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../testdata/encoding")
            .join(name)
    }

    fn test_options(dest: &Path, encoding: EncodingHint) -> ExtractOptions {
        ExtractOptions {
            dest: dest.to_path_buf(),
            conflict: ConflictPolicy::Overwrite,
            password: None,
            limits: Limits::default(),
            preserve_mtime: false,
            encoding,
        }
    }

    /// 解压路径必须使用与列表相同的编码覆盖：覆盖与探测不一致的夹具
    /// （EFS 标志误置的 GBK 包）里，列表解出 `会议记录.docx`，落盘文件名
    /// 也必须是 `会议记录.docx`。若 `extract_entries` 打开读取器时漏传覆盖，
    /// 读取器会按乱码名字建索引，条目查找不到、本测试失败。
    #[test]
    fn extraction_uses_the_same_encoding_override_as_the_listing() {
        let archive = encoding_fixture("gbk-flagged.zip");
        let dest = tempfile::tempdir().unwrap();
        let hint = EncodingHint::Fixed(Encoding::Gbk);

        let listing = service::list_with_encoding(&archive, None, hint).unwrap();
        assert_eq!(listing.entries[1].path.as_str(), "会议记录.docx");

        let report = extract_entries(
            &archive,
            listing.entries,
            test_options(dest.path(), hint),
            &zex_core::progress::NoopProgress,
            &CancelToken::new(),
        )
        .unwrap();

        assert_eq!(report.written, 2);
        let extracted = dest.path().join("会议记录.docx");
        assert!(extracted.is_file(), "解压文件名必须与列表一致");
        assert_eq!(fs::read_to_string(&extracted).unwrap(), "report");
    }

    /// 单条解压（临时打开）同样要按覆盖查找条目，否则列表里正确的名字
    /// 在这里会匹配不上。
    #[test]
    fn single_entry_extraction_uses_the_encoding_override() {
        let archive = encoding_fixture("gbk-flagged.zip");
        let dest = tempfile::tempdir().unwrap();

        let extracted = extract_entry_to(
            &archive,
            "会议记录.docx",
            dest.path(),
            ConflictPolicy::Overwrite,
            None,
            EncodingHint::Fixed(Encoding::Gbk),
        )
        .unwrap();

        assert_eq!(extracted, dest.path().join("会议记录.docx"));
        assert_eq!(fs::read_to_string(&extracted).unwrap(), "report");
    }

    /// 覆盖与自动探测不一致（强制 CP437）的流式归档：列表与解压必须同用
    /// 覆盖，落盘文件名与列表（哪怕乱码）逐字一致。
    #[test]
    fn streaming_extraction_agrees_with_the_listing_under_a_divergent_override() {
        let archive = encoding_fixture("gbk-names.tar.gz");
        let dest = tempfile::tempdir().unwrap();
        let hint = EncodingHint::Fixed(Encoding::Cp437);

        let listing = service::list_with_encoding(&archive, None, hint).unwrap();
        let listed: Vec<_> = listing
            .entries
            .iter()
            .map(|entry| entry.path.as_str().to_owned())
            .collect();
        assert_ne!(listed[1], "会议记录.docx", "强制 CP437 会得到乱码名字");

        let report = extract_entries(
            &archive,
            listing.entries,
            test_options(dest.path(), hint),
            &zex_core::progress::NoopProgress,
            &CancelToken::new(),
        )
        .unwrap();

        assert_eq!(report.written, 2);
        for name in &listed {
            assert!(dest.path().join(name).is_file(), "{name} 必须与列表一致");
        }
    }

    /// 不覆盖时列表与解压都保持现状：落盘文件名与列表的乱码一致。
    #[test]
    fn extraction_without_the_override_keeps_the_existing_behaviour() {
        let archive = encoding_fixture("gbk-flagged.zip");
        let dest = tempfile::tempdir().unwrap();

        let listing = service::list(&archive, None).unwrap();
        let mojibake = listing.entries[1].path.as_str().to_owned();
        assert_ne!(mojibake, "会议记录.docx");

        let report = extract_entries(
            &archive,
            listing.entries,
            test_options(dest.path(), EncodingHint::Auto),
            &zex_core::progress::NoopProgress,
            &CancelToken::new(),
        )
        .unwrap();

        assert_eq!(report.written, 2);
        assert!(dest.path().join(&mojibake).is_file());
    }

    #[test]
    fn old_open_dirs_are_removed_and_recent_ones_are_kept() {
        let root = tempfile::tempdir().unwrap();
        let recent = root.path().join("recent");
        fs::create_dir(&recent).unwrap();

        cleanup_open_dirs_older_than(root.path(), Duration::from_secs(24 * 60 * 60));
        assert!(recent.exists());

        cleanup_open_dirs_older_than(root.path(), Duration::ZERO);
        assert!(!recent.exists());
    }

    #[test]
    fn executable_names_require_confirmation_case_insensitively() {
        for extension in [
            "exe",
            "bat",
            "cmd",
            "com",
            "scr",
            "msi",
            "ps1",
            "vbs",
            "hta",
            "lnk",
            "js",
            "jse",
            "wsf",
            "wsh",
            "cpl",
            "msc",
            "pif",
            "application",
            "appref-ms",
            "reg",
            "vbe",
            "jar",
            "chm",
            "settingcontent-ms",
            "msix",
            "appx",
            "appxbundle",
            "msixbundle",
            "appinstaller",
        ] {
            assert!(
                is_executable_name(&format!("tools/setup.{extension}")),
                "{extension}"
            );
        }

        assert!(is_executable_name("SETUP.EXE"));
        assert!(is_executable_name("setup.exe."));
        assert!(is_executable_name("setup.exe   "));
        assert!(!is_executable_name("notes.exe.txt"));
        assert!(!is_executable_name("no-extension"));
        assert!(!is_executable_name("nested/folder/"));
    }

    #[test]
    fn unconfirmed_executables_are_refused_before_extraction() {
        for entry in ["setup.vbe", "payload.jar"] {
            let error = ensure_entry_execution(entry, false).unwrap_err();
            assert_eq!(error.kind, ErrorKind::Unsupported);
            assert_eq!(error.entry.as_deref(), Some(entry));
        }

        assert!(ensure_entry_execution("setup.vbe", true).is_ok());
        assert!(ensure_entry_execution("notes.txt", false).is_ok());
    }

    #[test]
    fn cancel_only_matches_the_requested_task_id() {
        let first = CancelToken::new();
        let mut slot = Some((7, first.clone()));

        assert!(!cancel_task(&mut slot, 8));
        assert!(!first.is_cancelled());
        assert_eq!(slot.as_ref().map(|(id, _)| *id), Some(7));

        assert!(cancel_task(&mut slot, 7));
        assert!(first.is_cancelled());
        assert!(slot.is_none());
    }

    #[test]
    fn external_urls_must_be_https_without_whitespace() {
        assert!(is_https_url("https://github.com/sutonzex/zex-arc"));
        assert!(!is_https_url("http://example.com"));
        assert!(!is_https_url("file:///C:/Windows/System32"));
        assert!(!is_https_url("https://"));
        assert!(!is_https_url("https://example.com/a b"));
        assert!(!is_https_url("https://example.com/\nnext"));
    }

    #[test]
    fn only_directories_past_the_age_threshold_are_stale() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let old = now - Duration::from_secs(90_000);
        let fresh = now - Duration::from_secs(60);

        assert!(is_stale(old, now, Duration::from_secs(86_400)));
        assert!(!is_stale(fresh, now, Duration::from_secs(86_400)));
        // 时钟回拨产生的“未来”时间不能删除。
        assert!(!is_stale(
            now + Duration::from_secs(60),
            now,
            Duration::from_secs(86_400)
        ));
    }

    #[test]
    fn open_dirs_use_the_timestamp_counter_scheme() {
        let root = tempfile::tempdir().unwrap();
        let dir = create_unique_open_dir(root.path()).unwrap();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let (stamp, rest) = name.split_once('-').unwrap();

        assert!(stamp.parse::<u128>().is_ok());
        assert!(!rest.is_empty());
    }
}
