//! ZexArch 的 egui 桌面壳。

mod app;
mod fonts;
mod i18n;
mod jobs;
mod theme;
mod ui;

fn main() -> eframe::Result {
    let (forward_tx, forward_rx) = std::sync::mpsc::channel();
    let instance = match zex_app::acquire(move |path| {
        let _ = forward_tx.send(path);
    }) {
        Ok(Some(instance)) => Some(instance),
        Ok(None) => {
            if let Some(path) = zex_app::archive_from_args(std::env::args().skip(1)) {
                let _ = zex_app::forward(&path);
            }
            return Ok(());
        }
        Err(error) => {
            eprintln!("zex-arch: single instance unavailable: {error}");
            None
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ZexArch")
            .with_inner_size([1000.0, 640.0])
            .with_min_inner_size([860.0, 520.0])
            .with_maximized(true)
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
