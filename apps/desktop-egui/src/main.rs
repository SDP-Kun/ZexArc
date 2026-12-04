//! ZexArch 的 egui 桌面壳。

mod app;
mod fonts;
mod i18n;
mod jobs;
mod theme;
mod ui;

fn main() -> eframe::Result {
    // 清理超过 7 天的「打开归档内文件」缓存。
    zex_app::cleanup_open_cache(std::time::Duration::from_secs(7 * 24 * 60 * 60));

    let (forward_tx, forward_rx) = std::sync::mpsc::channel();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let new_window = args.iter().any(|arg| arg == "--new-window");

    let instance = if new_window {
        // 打开嵌套压缩包时用独立窗口，跳过单实例。
        None
    } else {
        match zex_app::acquire(move |path| {
            let _ = forward_tx.send(path);
        }) {
            Ok(Some(instance)) => Some(instance),
            Ok(None) => {
                if let Some(path) = zex_app::archive_from_args(args.iter().cloned()) {
                    let _ = zex_app::forward(&path);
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
        Box::new(move |cc| Ok(Box::new(app::ZexApp::new(cc, forward_rx)))),
    )
}
