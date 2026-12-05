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
    let activate = args.iter().any(|arg| arg == "--activate");
    let parsed = match zex_app::parse_shell_args(&args) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("zex-arch: {error}");
            std::process::exit(2);
        }
    };
    let has_archive = zex_app::archive_from_args(args.iter().cloned()).is_some();
    let opens_new_window = opens_new_window(new_window, parsed.as_ref(), has_archive);
    let initial = if new_window {
        zex_app::archive_from_args(args.iter().cloned()).map(|path| {
            if activate {
                // 由双击派生的新窗口仍遵守「双击压缩包」设置（含先询问）。
                ShellCommand::Activate(PathBuf::from(path))
            } else {
                ShellCommand::Open(PathBuf::from(path))
            }
        })
    } else if let Some(command) = parsed {
        Some(command)
    } else {
        zex_app::archive_from_args(args.iter().cloned())
            .map(|path| ShellCommand::Activate(PathBuf::from(path)))
    };

    let activation_action = match &initial {
        Some(ShellCommand::Activate(path)) => {
            let settings = zex_app::load_settings(&zex_app::settings_path());
            Some(zex_app::resolve_double_click(&settings.double_click, path, None).action)
        }
        _ => None,
    };
    // 「先询问」启动时直接显示小询问窗，不先创建主界面。
    let startup_ask = activation_action == Some(zex_app::DoubleClickAction::Ask);
    // 外壳/双击发起的解压、压缩任务只开小任务窗，不显示主列表。
    let task_mode = match &initial {
        Some(
            ShellCommand::ExtractHere(_)
            | ShellCommand::ExtractTo(_)
            | ShellCommand::Compress(_)
            | ShellCommand::Append(_),
        ) => true,
        Some(ShellCommand::Activate(_)) => matches!(
            activation_action,
            Some(
                zex_app::DoubleClickAction::ExtractHere
                    | zex_app::DoubleClickAction::ExtractToFolder
            )
        ),
        _ => false,
    };
    let task_compress = matches!(
        &initial,
        Some(ShellCommand::Compress(_) | ShellCommand::Append(_))
    );
    let task_auto_close = task_mode && !task_compress;

    let (forward_tx, forward_rx) = std::sync::mpsc::channel();
    let instance = if new_window {
        // 由已有实例派生出的新窗口不参与单实例。
        None
    } else {
        match zex_app::acquire(move |message| {
            let _ = forward_tx.send(message);
            app::wake_forward_ui();
        }) {
            Ok(Some(instance)) => Some(instance),
            // 已有实例时为另一个归档派生 --new-window 子进程；原实例继续持有
            // 单实例服务，无参数启动仍能聚焦它。
            Ok(None) if opens_new_window => {
                if let Some(command) = &initial {
                    if spawn_new_window(command).is_err() {
                        let _ = zex_app::forward(&zex_app::encode_forward(command));
                    }
                }
                return Ok(());
            }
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

    let (inner_size, min_size) = if startup_ask {
        ([436.0, 300.0], [320.0, 200.0])
    } else if task_mode {
        if task_compress {
            ([620.0, 700.0], [520.0, 560.0])
        } else {
            ([460.0, 300.0], [420.0, 280.0])
        }
    } else {
        ([1000.0, 640.0], [860.0, 520.0])
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZexArch")
        .with_inner_size(inner_size)
        .with_min_inner_size(min_size)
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
        Box::new(move |cc| {
            Ok(Box::new(app::ZexApp::new(
                cc,
                forward_rx,
                initial,
                startup_ask,
                task_mode,
                task_auto_close,
            )))
        }),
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

/// 为另一个归档派生一个独立窗口进程。
fn spawn_new_window(command: &ShellCommand) -> Result<(), String> {
    let path = match command {
        ShellCommand::Activate(path) | ShellCommand::Open(path) => path,
        _ => return Err("not an archive-open command".to_owned()),
    };
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut command_line = std::process::Command::new(executable);
    command_line.arg("--new-window");
    if matches!(command, ShellCommand::Activate(_)) {
        command_line.arg("--activate");
    }
    command_line
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// 打开另一个归档时使用独立窗口；无参数启动仍复用已运行实例。
fn opens_new_window(new_window: bool, command: Option<&ShellCommand>, has_archive: bool) -> bool {
    new_window
        || matches!(command, Some(ShellCommand::Open(_)))
        || (command.is_none() && has_archive)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_archive_launch_opens_a_new_window() {
        assert!(opens_new_window(false, None, true));
        assert!(!opens_new_window(false, None, false));
    }

    #[test]
    fn shell_extract_still_uses_the_single_instance_queue() {
        let command = ShellCommand::ExtractHere(vec![PathBuf::from("a.zip")]);
        assert!(!opens_new_window(false, Some(&command), true));
    }

    #[test]
    fn shell_open_opens_a_new_window() {
        let command = ShellCommand::Open(PathBuf::from("a.zip"));
        assert!(opens_new_window(false, Some(&command), true));
    }

    #[test]
    fn new_window_flag_always_opens_a_new_window() {
        assert!(opens_new_window(true, None, false));
    }
}
