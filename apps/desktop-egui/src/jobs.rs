//! 后台任务：文件对话框、打开归档、解压与事件回传。

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use zex_app::{
    is_supported_archive, list_archive, run_extract, ArchiveListing, ExtractProgress,
    ExtractRequest,
};
use zex_core::extract::{ConflictPolicy, ExtractReport};
use zex_core::progress::CancelToken;

/// UI 发给后台任务的命令。
#[derive(Debug, Clone)]
pub enum Command {
    OpenDialog,
    OpenPath(PathBuf),
    ExtractDialog {
        archive: PathBuf,
        entries: Option<Vec<String>>,
        cancel: CancelToken,
    },
    Extract {
        request: ExtractRequest,
        cancel: CancelToken,
    },
}

/// 后台任务回传给 UI 的事件。
pub enum Event {
    Opened(ArchiveListing),
    OpenFailed(String),
    ExtractProgress(ExtractProgress),
    ExtractDone(ExtractReport),
    ExtractFailed {
        kind: String,
        request: ExtractRequest,
    },
    ExtractCancelled,
}

/// 启动后台线程。
pub fn spawn_worker(rx: Receiver<Command>, tx: Sender<Event>, ctx: egui::Context) {
    std::thread::spawn(move || {
        while let Ok(command) = rx.recv() {
            match command {
                Command::OpenDialog => {
                    if let Some(path) = pick_archive() {
                        open_archive(&tx, &ctx, path);
                    }
                }
                Command::OpenPath(path) => open_archive(&tx, &ctx, path),
                Command::ExtractDialog {
                    archive,
                    entries,
                    cancel,
                } => {
                    let Some(dest) = rfd::FileDialog::new()
                        .set_title("选择解压目标文件夹")
                        .pick_folder()
                    else {
                        let _ = tx.send(Event::ExtractCancelled);
                        ctx.request_repaint();
                        continue;
                    };
                    let request = ExtractRequest {
                        archive,
                        dest,
                        conflict: ConflictPolicy::Overwrite,
                        entries,
                        password: None,
                        encoding: None,
                    };
                    run_extract_job(&tx, &ctx, request, cancel);
                }
                Command::Extract { request, cancel } => {
                    run_extract_job(&tx, &ctx, request, cancel);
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

fn open_archive(tx: &Sender<Event>, ctx: &egui::Context, path: PathBuf) {
    match list_archive(&path, None, None) {
        Ok(listing) => {
            let _ = tx.send(Event::Opened(listing));
        }
        Err(error) => {
            eprintln!("zex-arch: open failed: {error}");
            let _ = tx.send(Event::OpenFailed(format!("{:?}", error.kind)));
        }
    }
    ctx.request_repaint();
}

fn run_extract_job(
    tx: &Sender<Event>,
    ctx: &egui::Context,
    request: ExtractRequest,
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
            let _ = tx.send(Event::ExtractDone(report));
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
pub fn first_archive_arg(args: impl Iterator<Item = String>) -> Option<PathBuf> {
    for arg in args {
        if arg.starts_with('-') {
            continue;
        }
        let path = PathBuf::from(arg);
        if path.is_file() && is_supported_archive(&path) {
            return Some(path);
        }
    }
    None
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
}
