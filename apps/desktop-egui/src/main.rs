//! ZexArch —— egui 桌面壳。

mod app;
mod fonts;
mod i18n;
mod jobs;
mod theme;
mod ui;

use std::path::PathBuf;

use zex_app::ShellCommand;

fn main() -> eframe::Result {
    // 启动时清理 7 天前的打开/创建缓存。
    zex_app::cleanup_open_cache(std::time::Duration::from_secs(7 * 24 * 60 * 60));

    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--uninstall-shell") {
        let _ = zex_app::unregister_context_menu();
        let _ = zex_app::unregister_file_associations();
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--register-shell") {
        return register_shell();
    }

    let new_window = args.iter().any(|arg| arg == "--new-window");
    let initial = if new_window {
        zex_app::archive_from_args(args.iter().cloned())
            .map(|path| ShellCommand::Open(PathBuf::from(path)))
    } else if let Some(command) = zex_app::parse_shell_args(&args).unwrap_or(None) {
        Some(command)
    } else {
        zex_app::archive_from_args(args.iter().cloned())
            .map(|path| ShellCommand::Activate(PathBuf::from(path)))
    };

    let (forward_tx, forward_rx) = std::sync::mpsc::channel();
    let instance = if new_window {
        // 嵌套压缩包使用独立窗口，不参与单实例。
        None
    } else {
        match zex_app::acquire(move |message| {
            let _ = forward_tx.send(message);
        }) {
            Ok(Some(instance)) => Some(instance),
            Ok(None) => {
                if let Some(command) = &initial {
                    let _ = zex_app::forward(&zex_app::encode_forward(command));
                } else {
                    let _ = zex_app::forward_show();
                }
                return Ok(());
            }
            Err(error) => {
                eprintln!("zex-arch: single instance unavailable: {error}");
                None
            }
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ZexArch")
            .with_inner_size([1000.0, 640.0])
            .with_min_inner_size([860.0, 520.0])
            .with_decorations(false),
        ..Default::default()
    };

    let _instance = instance;
    eframe::run_native(
        "ZexArch",
        options,
        Box::new(move |cc| Ok(Box::new(app::ZexApp::new(cc, forward_rx, initial)))),
    )
}

fn register_shell() -> eframe::Result {
    let Ok(exe) = std::env::current_exe() else {
        eprintln!("zex-arch: cannot locate the executable");
        return Ok(());
    };
    let dll = exe.with_file_name(format!("zex-shell-win-{}.dll", env!("CARGO_PKG_VERSION")));
    let paths = zex_app::ShellPaths { exe, dll };
    if let Err(error) = zex_app::register_context_menu(&paths) {
        eprintln!("zex-arch: register context menu failed: {error}");
    }
    if let Err(error) = zex_app::register_file_associations(&paths) {
        eprintln!("zex-arch: register file associations failed: {error}");
    }
    Ok(())
}
