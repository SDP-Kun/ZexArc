//! Tauri 命令层：DTO、进度事件与取消。
//!
//! Rust 侧只返回机器可读错误（[`ArchiveErrorDto`]）；[`ArchiveError::detail`]
//! 仅写入 stderr 供日志排查，不进入前端。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};
use zex_core::error::ArchiveError;
use zex_core::extract::{extract, ConflictPolicy, ExtractOptions, ExtractReport};
use zex_core::limits::Limits;
use zex_core::progress::{CancelToken, ProgressSink};

use crate::service::{self, ArchiveListing};

/// 解压进度事件名。
const EVENT_PROGRESS: &str = "extract://progress";

/// 常规进度事件的最小发送间隔；开始与结束事件不受节流限制。
const PROGRESS_INTERVAL: Duration = Duration::from_millis(33);

/// 应用全局状态。
#[derive(Default)]
pub struct AppState {
    /// 正在运行的解压任务的（任务 id, 取消令牌）；空闲时为 `None`。
    pub cancel: Mutex<Option<(u64, CancelToken)>>,
    /// 单调递增的任务 id，用于区分先后重叠的解压调用。
    next_task_id: AtomicU64,
}

impl AppState {
    /// 取出取消令牌槽；锁中毒时复用内部值，保证取消始终可用。
    fn cancel_slot(&self) -> MutexGuard<'_, Option<(u64, CancelToken)>> {
        self.cancel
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
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ExtractRequest {
    /// 解压目标目录。
    pub dest: String,
    /// 目标已存在时的处理策略，缺省为覆盖。
    #[serde(default)]
    pub conflict: ConflictPolicyDto,
}

/// 列出归档条目。
#[tauri::command]
pub fn list_entries(path: String) -> Result<ArchiveListing, ArchiveErrorDto> {
    service::list(Path::new(&path)).map_err(ArchiveErrorDto::from)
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
    let task_id = state.next_task_id.fetch_add(1, Ordering::Relaxed);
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

/// 取消当前解压任务；没有任务时无副作用。
#[tauri::command]
pub fn cancel_extract(state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Some((_, token)) = state.cancel_slot().take() {
        token.cancel();
    }
    Ok(())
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

    open_in_file_manager(dir).map_err(|error| {
        eprintln!("zex-arch: failed to open folder {path}: {error}");
        ArchiveErrorDto {
            kind: "Io".to_owned(),
            entry: None,
        }
    })
}

/// 调用各平台默认的文件管理器。
#[cfg(target_os = "windows")]
fn open_in_file_manager(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("explorer")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn open_in_file_manager(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_in_file_manager(path: &Path) -> std::io::Result<()> {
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
    let mut reader = service::open_reader(path)?;
    let entries = reader.entries()?;
    let total = entries.iter().map(|entry| entry.size).sum::<u64>();
    let progress = ProgressReporter::new(app.clone(), total);
    progress.emit(true);

    let options = ExtractOptions {
        dest: PathBuf::from(&request.dest),
        conflict: request.conflict.into(),
        limits: Limits::default(),
        preserve_mtime: false,
    };

    extract(reader.as_mut(), &entries, &options, &progress, cancel)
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
}
