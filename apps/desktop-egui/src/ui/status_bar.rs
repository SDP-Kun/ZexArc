//! 状态栏：条目统计 + 右侧偏好控件。

use egui::{Align, Layout, RichText, Sense, Stroke};
use zex_app::{LanguageSetting, Settings, ThemeSetting, ViewMode};
use zex_core::Entry;

use crate::i18n::{t, Key};
use crate::theme::palette;
use crate::ui::icons;

use super::format_bytes;

/// 状态栏交互结果。
pub struct StatusOutcome {
    pub open_settings: bool,
    pub changed: bool,
}

/// 画出状态栏。
pub fn show_status_bar(
    ui: &mut egui::Ui,
    entries: &[Entry],
    encoding: &str,
    view_mode: &mut ViewMode,
    settings: &mut Settings,
) -> StatusOutcome {
    let p = palette(ui.ctx());
    let mut outcome = StatusOutcome {
        open_settings: false,
        changed: false,
    };

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.available_height()),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let files: Vec<&Entry> = entries.iter().filter(|entry| !entry.is_dir).collect();
            let total = files.iter().filter_map(|entry| entry.size).sum::<u64>();
            let compressed = files
                .iter()
                .filter_map(|entry| entry.compressed)
                .sum::<u64>();

            ui.label(
                RichText::new(format!("{} 个项目", entries.len()))
                    .size(11.5)
                    .strong()
                    .color(p.text),
            );
            ui.label(RichText::new("·").size(11.5).color(p.text2));
            ui.label(
                RichText::new(format!("共 {}", format_bytes(Some(total))))
                    .size(11.5)
                    .color(p.text2),
            );
            ui.label(RichText::new("·").size(11.5).color(p.text2));
            ui.label(
                RichText::new(format!("压缩后 {}", format_bytes(Some(compressed))))
                    .size(11.5)
                    .color(p.text2),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("编码: {encoding}"))
                        .size(11.5)
                        .color(p.text2),
                );

                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(22.0, 20.0), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 5.0, p.hover);
                }
                icons::paint_gear(ui.painter(), rect.shrink(4.0), p.text2);
                if response.clicked() {
                    outcome.open_settings = true;
                }
                response.on_hover_text(t(settings.language, Key::Settings));

                segment(ui, p.border, |ui| {
                    if ui
                        .selectable_label(
                            settings.language == LanguageSetting::ZhCn,
                            RichText::new("中文").size(11.5),
                        )
                        .clicked()
                    {
                        settings.language = LanguageSetting::ZhCn;
                        outcome.changed = true;
                    }
                    if ui
                        .selectable_label(
                            settings.language == LanguageSetting::En,
                            RichText::new("EN").size(11.5),
                        )
                        .clicked()
                    {
                        settings.language = LanguageSetting::En;
                        outcome.changed = true;
                    }
                });

                segment(ui, p.border, |ui| {
                    if ui
                        .selectable_label(
                            settings.theme == ThemeSetting::System,
                            RichText::new("自动").size(11.5),
                        )
                        .clicked()
                    {
                        settings.theme = ThemeSetting::System;
                        outcome.changed = true;
                    }
                    if ui
                        .selectable_label(
                            settings.theme == ThemeSetting::Light,
                            RichText::new("浅").size(11.5),
                        )
                        .clicked()
                    {
                        settings.theme = ThemeSetting::Light;
                        outcome.changed = true;
                    }
                    if ui
                        .selectable_label(
                            settings.theme == ThemeSetting::Dark,
                            RichText::new("深").size(11.5),
                        )
                        .clicked()
                    {
                        settings.theme = ThemeSetting::Dark;
                        outcome.changed = true;
                    }
                });

                segment(ui, p.border, |ui| {
                    if ui
                        .selectable_label(
                            *view_mode == ViewMode::Tree,
                            RichText::new(t(settings.language, Key::ViewTree)).size(11.5),
                        )
                        .clicked()
                    {
                        *view_mode = ViewMode::Tree;
                    }
                    if ui
                        .selectable_label(
                            *view_mode == ViewMode::Browser,
                            RichText::new(t(settings.language, Key::ViewBrowser)).size(11.5),
                        )
                        .clicked()
                    {
                        *view_mode = ViewMode::Browser;
                    }
                });
            });
        },
    );

    outcome
}

/// 原 UI 的 `.zx-segment` 外观。
fn segment(ui: &mut egui::Ui, border: egui::Color32, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .stroke(Stroke::new(1.0, border))
        .corner_radius(5)
        .inner_margin(egui::Margin::symmetric(2, 1))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(contents);
        });
}
