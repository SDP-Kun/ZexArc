//! ZexArch —— egui 桌面壳。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod drag_out;
mod fonts;
mod i18n;
mod jobs;
mod theme;
mod ui;

use std::path::PathBuf;

use zex_app::ShellCommand;

fn main() -> eframe::Result {
    // 启动时清理 7 天前的打开/创建/拖出缓存。
    zex_app::cleanup_open_cache(std::time::Duration::from_secs(7 * 24 * 60 * 60));
    drag_out::cleanup_drag_cache(std::time::Duration::from_secs(7 * 24 * 60 * 60));

    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--uninstall-shell") {
        let mut errors = Vec::new();
        if let Err(error) = zex_app::unregister_context_menu() {
            errors.push(error);
        }
        if let Err(error) = zex_app::unregister_file_associations() {
            errors.push(error);
        }
        let mut settings = zex_app::load_settings(&zex_app::settings_path());
        settings.shell_context_menu = false;
        settings.file_associations = false;
        let _ = zex_app::save_settings(&zex_app::settings_path(), &settings);
        let _ = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Get-AppxPackage -Name ZexArch.Shell | Remove-AppxPackage",
            ])
            .status();
        if errors.is_empty() {
            return Ok(());
        }
        for error in errors {
            eprintln!("zex-arch: uninstall shell failed: {error}");
        }
        std::process::exit(1);
    }
    if args.iter().any(|arg| arg == "--register-shell") {
        return register_shell();
    }

    let new_window = args.iter().any(|arg| arg == "--new-window");
    let parsed = match zex_app::parse_shell_args(&args) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("zex-arch: {error}");
            std::process::exit(2);
        }
    };
    let initial = if new_window {
        zex_app::archive_from_args(args.iter().cloned())
            .map(|path| ShellCommand::Open(PathBuf::from(path)))
    } else if let Some(command) = parsed {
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

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZexArch")
        .with_inner_size([1000.0, 640.0])
        .with_min_inner_size([860.0, 520.0])
        .with_decorations(false);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let _instance = instance;
    eframe::run_native(
        "ZexArch",
        options,
        Box::new(move |cc| Ok(Box::new(app::ZexApp::new(cc, forward_rx, initial)))),
    )
}

/// 窗口/任务栏图标：读取构建时嵌入的 256px PNG。
fn window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon/256x256.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(&bytes[..]))
        .read_info()
        .ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    Some(egui::IconData {
        rgba: buffer[..info.buffer_size()].to_vec(),
        width: info.width,
        height: info.height,
    })
}

fn register_shell() -> eframe::Result {
    let Ok(exe) = std::env::current_exe() else {
        eprintln!("zex-arch: cannot locate the executable");
        return Ok(());
    };
    let dll = exe.with_file_name(format!("zex-shell-win-{}.dll", env!("CARGO_PKG_VERSION")));
    if !dll.exists() {
        eprintln!("zex-arch: shell DLL not found: {}", dll.display());
        std::process::exit(1);
    }
    let paths = zex_app::ShellPaths { exe, dll };
    let mut errors = Vec::new();
    if let Err(error) = zex_app::register_context_menu(&paths) {
        errors.push(format!("context menu: {error}"));
    }
    if let Err(error) = zex_app::register_file_associations(&paths) {
        errors.push(format!("file associations: {error}"));
    }
    if errors.is_empty() {
        let mut settings = zex_app::load_settings(&zex_app::settings_path());
        settings.shell_context_menu = true;
        settings.file_associations = true;
        let _ = zex_app::save_settings(&zex_app::settings_path(), &settings);
        return Ok(());
    }
    for error in errors {
        eprintln!("zex-arch: register shell failed: {error}");
    }
    std::process::exit(1);
}
