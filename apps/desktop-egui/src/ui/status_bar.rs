//! 状态栏：条目统计 + 右侧偏好控件。

use egui::{Align, Layout};
use zex_app::{LanguageSetting, ViewMode};
use zex_core::Entry;

use crate::i18n::{t, Key};

use super::format_bytes;

/// 画出状态栏；返回是否点击了设置按钮。
pub fn show_status_bar(
    ui: &mut egui::Ui,
    entries: &[Entry],
    view_mode: &mut ViewMode,
    language: LanguageSetting,
) -> bool {
    let mut open_settings = false;

    ui.horizontal(|ui| {
        let files: Vec<&Entry> = entries.iter().filter(|entry| !entry.is_dir).collect();
        let total = files.iter().filter_map(|entry| entry.size).sum::<u64>();
        let compressed = files
            .iter()
            .filter_map(|entry| entry.compressed)
            .sum::<u64>();

        ui.label(format!(
            "{} 个项目 · 共 {} · 压缩后 {}",
            entries.len(),
            format_bytes(Some(total)),
            format_bytes(Some(compressed))
        ));

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .button("⚙")
                .on_hover_text(t(language, Key::Settings))
                .clicked()
            {
                open_settings = true;
            }
            ui.selectable_value(view_mode, ViewMode::Browser, t(language, Key::ViewBrowser));
            ui.selectable_value(view_mode, ViewMode::Tree, t(language, Key::ViewTree));
        });
    });

    open_settings
}
