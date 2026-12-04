//! 状态栏：条目统计 + 右侧偏好控件。

use egui::{Align, Color32, Layout, RichText, Sense, Stroke};
use zex_app::{EncodingSetting, LanguageSetting, Settings, ThemeSetting, ViewMode};
use zex_core::Entry;

use crate::i18n::{t, Key};
use crate::theme::{palette, Palette};
use crate::ui::context_menu::show_context_menu;
use crate::ui::icons;

use super::format_bytes;

/// 状态栏交互结果。
pub struct StatusOutcome {
    pub open_settings: bool,
    pub changed: bool,
    /// 用户从编码菜单里选了新编码，需要以该编码重开当前归档。
    pub reopen_encoding: Option<EncodingSetting>,
}

/// 画出状态栏。
pub fn show_status_bar(
    ui: &mut egui::Ui,
    entries: &[Entry],
    encoding_hint: Option<&str>,
    archive_open: bool,
    view_mode: &mut ViewMode,
    settings: &mut Settings,
) -> StatusOutcome {
    let p = palette(ui.ctx());
    let mut outcome = StatusOutcome {
        open_settings: false,
        changed: false,
        reopen_encoding: None,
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
                let label = match encoding_hint {
                    Some(slug) => slug.to_owned(),
                    None => "auto".to_owned(),
                };
                let response = ui.add(
                    egui::Label::new(
                        RichText::new(format!("编码: {label}"))
                            .size(11.5)
                            .color(p.text2),
                    )
                    .sense(Sense::click()),
                );
                if response.clicked() && archive_open {
                    let position = ui
                        .ctx()
                        .pointer_latest_pos()
                        .unwrap_or_else(|| ui.max_rect().right_top());
                    let items = [
                        ("自动", 0),
                        ("UTF-8", 1),
                        ("GBK", 2),
                        ("Big5", 3),
                        ("Shift-JIS", 4),
                        ("CP437", 5),
                    ];
                    if let Some(index) = show_context_menu(ui.ctx(), position, &items) {
                        outcome.reopen_encoding = Some(encoding_setting(index));
                    }
                }
                response.on_hover_text("点击切换文件名编码");

                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 5.0, p.hover);
                }
                icons::paint_gear(ui.painter(), rect.shrink(4.0), p.text2);
                if response.clicked() {
                    outcome.open_settings = true;
                }
                response.on_hover_text(t(settings.language, Key::Settings));

                segment(ui, p.border, |ui| {
                    if segment_button(ui, &p, "中文", settings.language == LanguageSetting::ZhCn)
                    {
                        settings.language = LanguageSetting::ZhCn;
                        outcome.changed = true;
                    }
                    if segment_button(ui, &p, "EN", settings.language == LanguageSetting::En) {
                        settings.language = LanguageSetting::En;
                        outcome.changed = true;
                    }
                });

                segment(ui, p.border, |ui| {
                    if segment_button(ui, &p, "自动", settings.theme == ThemeSetting::System) {
                        settings.theme = ThemeSetting::System;
                        outcome.changed = true;
                    }
                    if segment_button(ui, &p, "浅", settings.theme == ThemeSetting::Light) {
                        settings.theme = ThemeSetting::Light;
                        outcome.changed = true;
                    }
                    if segment_button(ui, &p, "深", settings.theme == ThemeSetting::Dark) {
                        settings.theme = ThemeSetting::Dark;
                        outcome.changed = true;
                    }
                });

                segment(ui, p.border, |ui| {
                    if segment_button(
                        ui,
                        &p,
                        t(settings.language, Key::ViewTree),
                        *view_mode == ViewMode::Tree,
                    ) {
                        *view_mode = ViewMode::Tree;
                    }
                    if segment_button(
                        ui,
                        &p,
                        t(settings.language, Key::ViewBrowser),
                        *view_mode == ViewMode::Browser,
                    ) {
                        *view_mode = ViewMode::Browser;
                    }
                });
            });
        },
    );

    outcome
}

fn encoding_setting(index: usize) -> EncodingSetting {
    match index {
        1 => EncodingSetting::Utf8,
        2 => EncodingSetting::Gbk,
        3 => EncodingSetting::Big5,
        4 => EncodingSetting::ShiftJis,
        5 => EncodingSetting::Cp437,
        _ => EncodingSetting::Auto,
    }
}

/// 固定 22px 高的 segment 按钮，保证整条状态栏的中线一致。
fn segment_button(ui: &mut egui::Ui, p: &Palette, label: &str, selected: bool) -> bool {
    let base = if selected {
        p.accent_soft
    } else {
        Color32::TRANSPARENT
    };
    let hover = if selected { p.accent_soft } else { p.hover };
    let text = RichText::new(label)
        .size(11.5)
        .color(if selected { p.accent } else { p.text2 });

    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.weak_bg_fill = base;
        visuals.widgets.inactive.bg_fill = base;
        visuals.widgets.hovered.weak_bg_fill = hover;
        visuals.widgets.hovered.bg_fill = hover;
        visuals.widgets.active.weak_bg_fill = p.accent_soft;
        visuals.widgets.active.bg_fill = p.accent_soft;

        ui.add(
            egui::Button::new(text)
                .frame(true)
                .min_size(egui::vec2(0.0, 22.0))
                .corner_radius(4),
        )
        .clicked()
    })
    .inner
}

/// 原 UI 的 `.zx-segment` 外观。
fn segment(ui: &mut egui::Ui, border: Color32, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .stroke(Stroke::new(1.0, border))
        .corner_radius(5)
        .inner_margin(egui::Margin::symmetric(2, 1))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().button_padding = egui::vec2(6.0, 1.0);
            ui.horizontal(contents);
        });
}
