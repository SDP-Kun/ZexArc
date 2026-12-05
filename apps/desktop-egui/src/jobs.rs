//! 后台任务：文件对话框、打开归档、打开归档内条目、解压与事件回传。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

use zex_app::create_job::{run_create, CreateError, CreateProgress, CreateReport, CreateRequest};
use zex_app::edit_job::{run_edit, EditReport, EditRequest};
pub use zex_app::ExtractRequest;
use zex_app::{
    cleanup_create_cache, cleanup_open_cache, extract_entry_to, list_archive, run_extract,
    unique_open_dir, ArchiveListing, ExtractProgress,
};
use zex_core::extract::{ConflictPolicy, ExtractReport};
use zex_core::progress::CancelToken;

/// 打开一个归档的请求（含密码与编码覆盖）。
#[derive(Debug, Clone)]
pub struct OpenRequest {
    pub path: PathBuf,
    pub password: Option<String>,
    pub encoding: Option<String>,
}

/// 打开归档内单个条目的落盘方式。
#[derive(Debug, Clone)]
pub enum EntryOpenMode {
    /// 解压到临时缓存目录，然后用系统默认程序打开。
    Temp,
    /// 解压到指定目录（冲突时改名），再打开落盘文件。
    Folder(PathBuf),
    /// 解压到临时缓存目录，然后启动一个新窗口打开该压缩包。
    NewWindow,
}

/// 打开归档内单个条目的请求。
#[derive(Debug, Clone)]
pub struct EntryOpenRequest {
    pub archive: PathBuf,
    pub entry: String,
    pub mode: EntryOpenMode,
    pub password: Option<String>,
    pub encoding: Option<String>,
}

/// UI 发给后台任务的命令。
#[derive(Debug, Clone)]
pub enum Command {
    OpenDialog,
    OpenPath(OpenRequest),
    OpenEntry(EntryOpenRequest),
    OpenEntryInFolder {
        archive: PathBuf,
        entry: String,
        password: Option<String>,
        encoding: Option<String>,
    },
    OpenShell(PathBuf),
    ExtractDialog {
        archive: PathBuf,
        entries: Option<Vec<String>>,
        password: Option<String>,
        conflict: ConflictPolicy,
        encoding: Option<String>,
        open_folder_after: bool,
        cancel: CancelToken,
    },
    Extract {
        request: ExtractRequest,
        open_folder_after: bool,
        cancel: CancelToken,
    },
    Create {
        request: CreateRequest,
        cancel: CancelToken,
    },
    Edit {
        request: EditRequest,
        cancel: CancelToken,
    },
    Relist {
        path: PathBuf,
    },
}

/// 后台任务回传给 UI 的事件。
pub enum Event {
    Opened(ArchiveListing),
    OpenFailed {
        kind: String,
        request: OpenRequest,
    },
    EntryOpened,
    EntryOpenFailed {
        kind: String,
        request: EntryOpenRequest,
    },
    EntryOpenCancelled,
    ExtractProgress(ExtractProgress),
    ExtractDone(ExtractDoneEvent),
    ExtractFailed {
        kind: String,
        request: ExtractRequest,
    },
    ExtractCancelled,
    CreateProgress(CreateProgress),
    CreateDone(CreateReport),
    CreateFailed(CreateError),
    CreateCancelled,
    EditProgress(CreateProgress),
    EditDone(EditReport),
    EditFailed(CreateError),
    Refreshed(ArchiveListing),
    RelistFailed(String),
}

/// 一次解压完成的事件；附带目标目录与「解压后打开文件夹」开关。
#[derive(Debug, Clone)]
pub struct ExtractDoneEvent {
    pub report: ExtractReport,
    pub dest: PathBuf,
    pub open_folder_after: bool,
}

/// 启动后台线程。
pub fn spawn_worker(rx: Receiver<Command>, tx: Sender<Event>, ctx: egui::Context) {
    std::thread::spawn(move || {
        cleanup_open_cache(std::time::Duration::from_secs(7 * 24 * 60 * 60));
        cleanup_create_cache(std::time::Duration::from_secs(7 * 24 * 60 * 60));
        while let Ok(command) = rx.recv() {
            match command {
                Command::OpenDialog => {
                    if let Some(path) = pick_archive() {
                        open_archive(&tx, &ctx, &path, None, None);
                    }
                }
                Command::OpenPath(request) => open_archive(
                    &tx,
                    &ctx,
                    &request.path,
                    request.password.as_deref(),
                    request.encoding.as_deref(),
                ),
                Command::OpenEntry(request) => open_entry(&tx, &ctx, request),
                Command::OpenShell(path) => {
                    if let Err(message) = open_in_shell(&path) {
                        eprintln!("zex-arch: open shell failed: {message}");
                    }
                    ctx.request_repaint();
                }
                Command::OpenEntryInFolder {
                    archive,
                    entry,
                    password,
                    encoding,
                } => {
                    let Some(dest) = pick_folder() else {
                        let _ = tx.send(Event::EntryOpenCancelled);
                        ctx.request_repaint();
                        continue;
                    };
                    let request = EntryOpenRequest {
                        archive,
                        entry,
                        mode: EntryOpenMode::Folder(dest),
                        password,
                        encoding,
                    };
                    open_entry(&tx, &ctx, request);
                }
                Command::ExtractDialog {
                    archive,
                    entries,
                    password,
                    conflict,
                    encoding,
                    open_folder_after,
                    cancel,
                } => {
                    let Some(dest) = pick_folder() else {
                        let _ = tx.send(Event::ExtractCancelled);
                        ctx.request_repaint();
                        continue;
                    };
                    let request = ExtractRequest {
                        archive,
                        dest,
                        conflict,
                        entries,
                        password,
                        encoding,
                    };
                    run_extract_job(&tx, &ctx, request, open_folder_after, cancel);
                }
                Command::Extract {
                    request,
                    open_folder_after,
                    cancel,
                } => {
                    run_extract_job(&tx, &ctx, request, open_folder_after, cancel);
                }
                Command::Create { request, cancel } => {
                    run_create_job(&tx, &ctx, request, cancel);
                }
                Command::Edit { request, cancel } => {
                    run_edit_job(&tx, &ctx, request, cancel);
                }
                Command::Relist { path } => {
                    let event = match list_archive(&path, None, None) {
                        Ok(listing) => Event::Refreshed(listing),
                        Err(error) => Event::RelistFailed(error.detail),
                    };
                    let _ = tx.send(event);
                    ctx.request_repaint();
                }
            }
        }
    });
}

/// 选择归档文件。
fn pick_archive() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter(
            "Archives",
            &[
                "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "zst", "tgz", "tbz2", "txz",
            ],
        )
        .pick_file()
}

/// 选择目标目录。
fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("选择解压目标文件夹")
        .pick_folder()
}

fn open_archive(
    tx: &Sender<Event>,
    ctx: &egui::Context,
    path: &Path,
    password: Option<&str>,
    encoding: Option<&str>,
) {
    match list_archive(path, password, encoding) {
        Ok(listing) => {
            let _ = tx.send(Event::Opened(listing));
        }
        Err(error) => {
            eprintln!("zex-arch: open failed: {error}");
            let _ = tx.send(Event::OpenFailed {
                kind: format!("{:?}", error.kind),
                request: OpenRequest {
                    path: path.to_path_buf(),
                    password: password.map(str::to_owned),
                    encoding: encoding.map(str::to_owned),
                },
            });
        }
    }
    ctx.request_repaint();
}

fn open_entry(tx: &Sender<Event>, ctx: &egui::Context, request: EntryOpenRequest) {
    let dest = match &request.mode {
        EntryOpenMode::Temp | EntryOpenMode::NewWindow => match unique_open_dir() {
            Ok(path) => path,
            Err(error) => {
                eprintln!("zex-arch: cannot create open cache: {error}");
                let _ = tx.send(Event::EntryOpenFailed {
                    kind: "Io".to_owned(),
                    request: request.clone(),
                });
                ctx.request_repaint();
                return;
            }
        },
        EntryOpenMode::Folder(dest) => dest.clone(),
    };
    let conflict = match request.mode {
        EntryOpenMode::Folder(_) => ConflictPolicy::Rename,
        _ => ConflictPolicy::Overwrite,
    };

    match extract_entry_to(
        &request.archive,
        &request.entry,
        &dest,
        conflict,
        request.password.as_deref(),
        request.encoding.as_deref(),
    ) {
        Ok(path) => {
            let action_result = if matches!(request.mode, EntryOpenMode::NewWindow) {
                spawn_new_window(&path)
            } else {
                open_in_shell(&path)
            };
            if let Err(message) = action_result {
                eprintln!("zex-arch: open entry failed: {message}");
                let _ = tx.send(Event::EntryOpenFailed {
                    kind: "Io".to_owned(),
                    request: request.clone(),
                });
            } else {
                let _ = tx.send(Event::EntryOpened);
            }
        }
        Err(error) => {
            eprintln!("zex-arch: open entry failed: {error}");
            let _ = tx.send(Event::EntryOpenFailed {
                kind: format!("{:?}", error.kind),
                request,
            });
        }
    }
    ctx.request_repaint();
}

/// 用系统默认浏览器打开一个 URL。
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    open_in_shell(Path::new(url))
}

/// 用系统默认程序打开一个已存在的文件。
fn open_in_shell(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;

        let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let verb: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain([0])
            .collect();
        let handle = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        let code = handle as isize;
        if code > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW returned {code}"))
        }
    }

    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

/// 启动一个新窗口打开压缩包：绕过单实例，直接加载指定路径。
fn spawn_new_window(path: &Path) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    std::process::Command::new(executable)
        .arg("--new-window")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn run_create_job(
    tx: &Sender<Event>,
    ctx: &egui::Context,
    request: CreateRequest,
    cancel: CancelToken,
) {
    let progress_tx = tx.clone();
    let result = run_create(
        &request,
        &mut |progress| {
            let _ = progress_tx.send(Event::CreateProgress(progress));
            ctx.request_repaint();
        },
        &cancel,
    );

    let event = match result {
        Ok(report) => Event::CreateDone(report),
        Err(CreateError::Cancelled) => Event::CreateCancelled,
        Err(error) => Event::CreateFailed(error),
    };
    let _ = tx.send(event);
    ctx.request_repaint();
}

fn run_edit_job(
    tx: &Sender<Event>,
    ctx: &egui::Context,
    request: EditRequest,
    cancel: CancelToken,
) {
    let progress_tx = tx.clone();
    let result = run_edit(
        &request,
        &mut |progress| {
            let _ = progress_tx.send(Event::EditProgress(progress));
            ctx.request_repaint();
        },
        &cancel,
    );

    let event = match result {
        Ok(report) => Event::EditDone(report),
        Err(error) => Event::EditFailed(error),
    };
    let _ = tx.send(event);
    ctx.request_repaint();
}

fn run_extract_job(
    tx: &Sender<Event>,
    ctx: &egui::Context,
    request: ExtractRequest,
    open_folder_after: bool,
    cancel: CancelToken,
) {
    let retry = request.clone();
    let progress_tx = tx.clone();
    let result = run_extract(
        request,
        &move |event| {
            let _ = progress_tx.send(Event::ExtractProgress(event));
        },
        cancel,
    );

    match result {
        Ok(report) => {
            let _ = tx.send(Event::ExtractDone(ExtractDoneEvent {
                report,
                dest: retry.dest.clone(),
                open_folder_after,
            }));
        }
        Err(error) => {
            eprintln!("zex-arch: extract failed: {error}");
            let _ = tx.send(Event::ExtractFailed {
                kind: format!("{:?}", error.kind),
                request: retry,
            });
        }
    }
    ctx.request_repaint();
}

/// 从命令行参数里挑第一个「存在且受支持」的归档。
///
/// 跳过以 `-` 开头的开关与不存在的路径；多个归档只取第一个。
#[cfg(test)]
pub fn first_archive_arg(args: impl Iterator<Item = String>) -> Option<PathBuf> {
    for arg in args {
        if arg.starts_with('-') {
            continue;
        }
        let path = PathBuf::from(arg);
        if path.is_file() && zex_app::is_supported_archive(&path) {
            return Some(path);
        }
    }
    None
}

/// 是否需要密码类错误重试提示。
pub fn is_password_error(kind: &str) -> bool {
    matches!(kind, "PasswordRequired" | "WrongPassword")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_first_supported_archive_argument() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("b.zip");
        let second = dir.path().join("c.7z");
        std::fs::write(&first, b"x").unwrap();
        std::fs::write(&second, b"x").unwrap();

        let args = vec![
            "--flag".to_owned(),
            first.display().to_string(),
            second.display().to_string(),
        ];

        assert_eq!(first_archive_arg(args.into_iter()), Some(first));
    }

    #[test]
    fn skips_missing_files_and_flags() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.zip");

        let args = vec!["-v".to_owned(), missing.display().to_string()];

        assert_eq!(first_archive_arg(args.into_iter()), None);
    }

    #[test]
    fn detects_password_error_kinds() {
        assert!(is_password_error("PasswordRequired"));
        assert!(is_password_error("WrongPassword"));
        assert!(!is_password_error("Io"));
    }

    #[test]
    fn executable_extensions_come_from_zex_app() {
        assert!(zex_app::is_executable_entry("a.exe"));
        assert!(!zex_app::is_executable_entry("a.txt"));
    }
}
