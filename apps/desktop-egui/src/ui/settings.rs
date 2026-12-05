//! 设置页。
//!
//! 视觉对齐原 React UI：固定头部 + 正文滚动，正文限宽居中；分区标题 13px
//! 加粗，分区之间用分隔线；选项用「标签在上、胶囊组在下」的胶囊选项；开关用
//! 圆角拨杆；目标模板用细边框圆角输入框。

use egui::{Align, Color32, Layout, RichText, Sense, Stroke};
use zex_app::{
    ConflictSetting, DoubleClickAction, EncodingSetting, LanguageSetting, Settings, ThemeSetting,
    ViewMode,
};

use crate::i18n::{t, Key};
use crate::theme::{palette, Palette};

/// 设置页的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Back,
    Changed,
}

/// 画出设置页；任何字段变化都返回 [`SettingsAction::Changed`]。
pub fn show_settings(
    ui: &mut egui::Ui,
    language: LanguageSetting,
    settings: &mut Settings,
) -> SettingsAction {
    let p = palette(ui.ctx());
    let mut action = SettingsAction::None;

    show_header(ui, &p, language, &mut action);

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), ui.available_height()),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(720.0, ui.available_height()),
                    Layout::left_to_right(Align::Min),
                    |ui| {
                        ui.add_space(16.0);

                        // 外观
                        section_title(ui, &p, t(language, Key::Appearance));
                        legend(ui, &p, t(language, Key::Theme));
                        choice_group(
                            ui,
                            &p,
                            settings.theme,
                            &[
                                (ThemeSetting::System, t(language, Key::ThemeSystem)),
                                (ThemeSetting::Light, t(language, Key::ThemeLight)),
                                (ThemeSetting::Dark, t(language, Key::ThemeDark)),
                            ],
                            |value| {
                                settings.theme = value;
                                action = SettingsAction::Changed;
                            },
                        );
                        legend(ui, &p, t(language, Key::Language));
                        choice_group(
                            ui,
                            &p,
                            settings.language,
                            &[
                                (LanguageSetting::ZhCn, t(language, Key::LanguageZh)),
                                (LanguageSetting::En, t(language, Key::LanguageEn)),
                            ],
                            |value| {
                                settings.language = value;
                                action = SettingsAction::Changed;
                            },
                        );
                        section_divider(ui);

                        // 浏览
                        section_title(ui, &p, t(language, Key::Browsing));
                        legend(ui, &p, t(language, Key::DefaultView));
                        choice_group(
                            ui,
                            &p,
                            settings.default_view_mode,
                            &[
                                (ViewMode::Tree, t(language, Key::ViewTree)),
                                (ViewMode::Browser, t(language, Key::ViewBrowser)),
                            ],
                            |value| {
                                settings.default_view_mode = value;
                                action = SettingsAction::Changed;
                            },
                        );
                        legend(ui, &p, t(language, Key::Encoding));
                        choice_group(
                            ui,
                            &p,
                            settings.default_encoding,
                            &[
                                (EncodingSetting::Auto, t(language, Key::EncodingAuto)),
                                (EncodingSetting::Utf8, t(language, Key::EncodingUtf8)),
                                (EncodingSetting::Gbk, t(language, Key::EncodingGbk)),
                                (EncodingSetting::Big5, t(language, Key::EncodingBig5)),
                                (
                                    EncodingSetting::ShiftJis,
                                    t(language, Key::EncodingShiftJis),
                                ),
                                (EncodingSetting::Cp437, t(language, Key::EncodingCp437)),
                            ],
                            |value| {
                                settings.default_encoding = value;
                                action = SettingsAction::Changed;
                            },
                        );
                        section_divider(ui);

                        // 解压
                        section_title(ui, &p, t(language, Key::Extraction));
                        legend(ui, &p, t(language, Key::Conflict));
                        choice_group(
                            ui,
                            &p,
                            settings.conflict,
                            &[
                                (
                                    ConflictSetting::Overwrite,
                                    t(language, Key::ConflictOverwrite),
                                ),
                                (ConflictSetting::Skip, t(language, Key::ConflictSkip)),
                            ],
                            |value| {
                                settings.conflict = value;
                                action = SettingsAction::Changed;
                            },
                        );
                        if switch(
                            ui,
                            &p,
                            &mut settings.open_folder_after_extract,
                            t(language, Key::OpenFolderAfterExtract),
                        ) {
                            action = SettingsAction::Changed;
                        }
                        section_divider(ui);

                        // 双击压缩包
                        section_title(ui, &p, t(language, Key::DoubleClick));
                        legend(ui, &p, t(language, Key::DefaultAction));
                        choice_group(
                            ui,
                            &p,
                            settings.double_click.default_action,
                            &[
                                (DoubleClickAction::Open, t(language, Key::DoubleClickOpen)),
                                (
                                    DoubleClickAction::ExtractHere,
                                    t(language, Key::DoubleClickExtractHere),
                                ),
                                (
                                    DoubleClickAction::ExtractToFolder,
                                    t(language, Key::DoubleClickExtractToFolder),
                                ),
                                (DoubleClickAction::Ask, t(language, Key::DoubleClickAsk)),
                                (DoubleClickAction::None, t(language, Key::DoubleClickNone)),
                            ],
                            |value| {
                                settings.double_click.default_action = value;
                                action = SettingsAction::Changed;
                            },
                        );

                        text_input(
                            ui,
                            &p,
                            &mut settings.double_click.params.destination,
                            t(language, Key::Destination),
                            &mut action,
                        );

                        legend(ui, &p, t(language, Key::Conflict));
                        choice_group(
                            ui,
                            &p,
                            settings.double_click.params.conflict,
                            &[
                                (
                                    ConflictSetting::Overwrite,
                                    t(language, Key::ConflictOverwrite),
                                ),
                                (ConflictSetting::Skip, t(language, Key::ConflictSkip)),
                            ],
                            |value| {
                                settings.double_click.params.conflict = value;
                                action = SettingsAction::Changed;
                            },
                        );

                        legend(ui, &p, t(language, Key::Encoding));
                        choice_group(
                            ui,
                            &p,
                            settings.double_click.params.encoding,
                            &[
                                (EncodingSetting::Auto, t(language, Key::EncodingAuto)),
                                (EncodingSetting::Utf8, t(language, Key::EncodingUtf8)),
                                (EncodingSetting::Gbk, t(language, Key::EncodingGbk)),
                                (EncodingSetting::Big5, t(language, Key::EncodingBig5)),
                                (
                                    EncodingSetting::ShiftJis,
                                    t(language, Key::EncodingShiftJis),
                                ),
                                (EncodingSetting::Cp437, t(language, Key::EncodingCp437)),
                            ],
                            |value| {
                                settings.double_click.params.encoding = value;
                                action = SettingsAction::Changed;
                            },
                        );

                        if switch(
                            ui,
                            &p,
                            &mut settings.double_click.params.open_folder_after,
                            t(language, Key::OpenFolderAfterExtract),
                        ) {
                            action = SettingsAction::Changed;
                        }
                        section_divider(ui);

                        // 关于
                        section_title(ui, &p, t(language, Key::About));
                        about_row(ui, &p, t(language, Key::Version), "0.1.0");
                        about_row(ui, &p, t(language, Key::About), "MIT OR Apache-2.0");
                        ui.add_space(32.0);
                    },
                );
            },
        );
    });

    action
}

fn show_header(
    ui: &mut egui::Ui,
    p: &Palette,
    language: LanguageSetting,
    action: &mut SettingsAction,
) {
    let header_rect = ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 56.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(20.0);
            if back_button(ui, p, t(language, Key::Back)).clicked() {
                *action = SettingsAction::Back;
            }
            ui.add_space(14.0);
            ui.label(
                RichText::new(t(language, Key::Settings))
                    .size(16.0)
                    .strong()
                    .color(p.text),
            );
        },
    );
    ui.painter().hline(
        header_rect.response.rect.x_range(),
        header_rect.response.rect.bottom(),
        Stroke::new(1.0, p.border),
    );
}

/// 分区标题。
fn section_title(ui: &mut egui::Ui, p: &Palette, title: &str) {
    ui.add_space(18.0);
    ui.label(RichText::new(title).size(13.0).strong().color(p.text));
    ui.add_space(14.0);
}

/// 选项前的标签。
fn legend(ui: &mut egui::Ui, p: &Palette, label: &str) {
    ui.label(RichText::new(label).size(12.0).color(p.text2));
    ui.add_space(8.0);
}

/// 分区底部分隔线。
fn section_divider(ui: &mut egui::Ui) {
    ui.add_space(16.0);
    ui.separator();
}

/// 胶囊选项组。
fn choice_group<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    p: &Palette,
    selected: T,
    options: &[(T, &str)],
    mut on_change: impl FnMut(T),
) {
    egui::Frame::default()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(value, label) in options {
                    let is_selected = value == selected;
                    let base = if is_selected {
                        p.panel
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text = RichText::new(label).size(12.5).color(if is_selected {
                        p.text
                    } else {
                        p.text2
                    });
                    let changed = ui
                        .scope(|ui| {
                            let visuals = ui.visuals_mut();
                            visuals.widgets.inactive.weak_bg_fill = base;
                            visuals.widgets.inactive.bg_fill = base;
                            visuals.widgets.hovered.weak_bg_fill = p.hover;
                            visuals.widgets.hovered.bg_fill = p.hover;
                            ui.add(
                                egui::Button::new(text)
                                    .frame(false)
                                    .min_size(egui::vec2(0.0, 28.0))
                                    .corner_radius(6),
                            )
                            .clicked()
                        })
                        .inner;
                    if changed {
                        on_change(value);
                    }
                }
            });
        });
}

/// 圆角拨杆开关，返回是否被切换。
fn switch(ui: &mut egui::Ui, p: &Palette, checked: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(p.text));
        ui.add_space(12.0);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(38.0, 22.0), Sense::click());
        if response.clicked() {
            *checked = !*checked;
            changed = true;
        }

        let track_fill = if *checked { p.accent } else { p.track };
        ui.painter().rect_filled(rect, 999.0, track_fill);
        if !*checked {
            ui.painter().rect_stroke(
                rect,
                0.0,
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Middle,
            );
        }
        let thumb = egui::Rect::from_min_size(
            egui::pos2(
                rect.left() + 2.0 + 16.0 * if *checked { 1.0 } else { 0.0 },
                rect.top() + 2.0,
            ),
            egui::vec2(16.0, 16.0),
        );
        ui.painter()
            .circle_filled(thumb.center(), thumb.height() / 2.0, p.panel);
    });
    changed
}

/// 细边框圆角输入框。
fn text_input(
    ui: &mut egui::Ui,
    p: &Palette,
    text: &mut String,
    label: &str,
    action: &mut SettingsAction,
) {
    ui.label(RichText::new(label).size(12.0).color(p.text2));
    ui.add_space(8.0);
    egui::Frame::default()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(text)
                        .font(egui::FontId::proportional(13.0))
                        .desired_width(520.0),
                )
                .changed()
            {
                *action = SettingsAction::Changed;
            }
        });
    ui.add_space(12.0);
}

/// 关于区一行。
fn about_row(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(120.0, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.5).color(p.text2));
            },
        );
        ui.label(RichText::new(value).size(12.5).color(p.text));
    });
    ui.add_space(10.0);
}

/// 返回按钮：细边框圆角，箭头 + 文字。
fn back_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    let response = ui
        .add(
            egui::Button::new(RichText::new(format!("← {label}")).size(13.0).color(p.text))
                .frame(true)
                .min_size(egui::vec2(0.0, 30.0))
                .corner_radius(6),
        )
        .on_hover_text("返回主界面");
    if response.hovered() {
        ui.painter()
            .rect_filled(response.rect.expand(2.0), 6.0, p.hover);
    }
    response
}
