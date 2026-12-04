//! ZexArch 的 egui 桌面壳。

mod app;
mod fonts;
mod i18n;
mod jobs;
mod theme;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ZexArch")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([860.0, 520.0])
            .with_decorations(false),
        ..Default::default()
    };

    eframe::run_native(
        "ZexArch",
        options,
        Box::new(|cc| Ok(Box::new(app::ZexApp::new(cc)))),
    )
}
