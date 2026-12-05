//! 设置页。
//!
//! 视觉对齐原 React UI 的 .zx-settings 规则：56px 头部 + 1px 底线；正文
//! 24px 左右边距、720px 限宽左对齐；每个分区上下各 18px 并用 1px 线分隔；
//! 选项是「标签在上、胶囊组在下」；开关行左右分布；目标模板用细边框输入框。

use egui::{Align, Color32, FontId, Layout, RichText, Sense, Stroke};
use zex_app::{
    context_menu_registered, ConflictSetting, DoubleClickAction, EncodingSetting, LanguageSetting,
    Settings, ThemeSetting, ViewMode,
};

use crate::i18n::{t, Key};
use crate::theme::{palette, Palette};

/// 项目主页。
const PROJECT_URL: &str = "https://github.com/sutonzex/zex-arc";
/// 正文限宽，对应 .zx-settings__section 的 max-width: 720px。
const CONTENT_WIDTH: f32 = 720.0;
/// 分区上下内边距，对应 padding: 18px 0。
const SECTION_PADDING: f32 = 18.0;

/// 设置页的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Back,
    Changed,
    RepairShell,
    OpenDefaultApps,
    DisableAllIntegration,
}

/// 画出设置页；任何字段变化都返回 SettingsAction::Changed。
pub fn show_settings(
    ui: &mut egui::Ui,
    language: LanguageSetting,
    settings: &mut Settings,
) -> SettingsAction {
    let p = palette(ui.ctx());
    let mut action = SettingsAction::None;

    show_header(ui, &p, language, &mut action);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // 正文纵向间距全部由分区函数手动控制，避免和全局 item_spacing 叠加。
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
            let content_width = ui.available_width().min(CONTENT_WIDTH);
            egui::Frame::default()
                .inner_margin(egui::Margin {
                    left: 24,
                    right: 24,
                    top: 8,
                    bottom: 48,
                })
                .show(ui, |ui| {
                    // 固定内容宽度：分区线和输入框都以它为基准。
                    ui.set_width(content_width);

                    appearance_section(ui, &p, language, settings, &mut action);
                    divider(ui, &p);
                    browsing_section(ui, &p, language, settings, &mut action);
                    divider(ui, &p);
                    extraction_section(ui, &p, language, settings, &mut action);
                    divider(ui, &p);
                    double_click_section(ui, &p, language, settings, &mut action);
                    divider(ui, &p);
                    shell_section(ui, &p, language, settings, &mut action);
                    divider(ui, &p);
                    about_section(ui, &p, language);
                });
        });

    action
}

fn appearance_section(
    ui: &mut egui::Ui,
    p: &Palette,
    language: LanguageSetting,
    settings: &mut Settings,
    action: &mut SettingsAction,
) {
    section(ui, |ui| {
        section_title(ui, p, t(language, Key::Appearance));
        choice(
            ui,
            p,
            t(language, Key::Theme),
            settings.theme,
            &[
                (ThemeSetting::System, t(language, Key::ThemeSystem)),
                (ThemeSetting::Light, t(language, Key::ThemeLight)),
                (ThemeSetting::Dark, t(language, Key::ThemeDark)),
            ],
            None,
            |value| {
                settings.theme = value;
                *action = SettingsAction::Changed;
            },
        );
        choice(
            ui,
            p,
            t(language, Key::Language),
            settings.language,
            &[
                (LanguageSetting::ZhCn, t(language, Key::LanguageZh)),
                (LanguageSetting::En, t(language, Key::LanguageEn)),
            ],
            None,
            |value| {
                settings.language = value;
                *action = SettingsAction::Changed;
            },
        );
    });
}

fn browsing_section(
    ui: &mut egui::Ui,
    p: &Palette,
    language: LanguageSetting,
    settings: &mut Settings,
    action: &mut SettingsAction,
) {
    section(ui, |ui| {
        section_title(ui, p, t(language, Key::Browsing));
        choice(
            ui,
            p,
            t(language, Key::DefaultView),
            settings.default_view_mode,
            &[
                (ViewMode::Tree, t(language, Key::ViewTree)),
                (ViewMode::Browser, t(language, Key::ViewBrowser)),
            ],
            None,
            |value| {
                settings.default_view_mode = value;
                *action = SettingsAction::Changed;
            },
        );
        choice(
            ui,
            p,
            t(language, Key::DefaultEncoding),
            settings.default_encoding,
            &encoding_choices(language),
            Some(t(language, Key::DefaultEncodingHint)),
            |value| {
                settings.default_encoding = value;
                *action = SettingsAction::Changed;
            },
        );
    });
}

fn extraction_section(
    ui: &mut egui::Ui,
    p: &Palette,
    language: LanguageSetting,
    settings: &mut Settings,
    action: &mut SettingsAction,
) {
    section(ui, |ui| {
        section_title(ui, p, t(language, Key::Extraction));
        choice(
            ui,
            p,
            t(language, Key::Conflict),
            settings.conflict,
            &conflict_choices(language),
            None,
            |value| {
                settings.conflict = value;
                *action = SettingsAction::Changed;
            },
        );
        if switch_row(
            ui,
            p,
            &mut settings.open_folder_after_extract,
            t(language, Key::OpenFolderAfterExtract),
            Some(t(language, Key::OpenFolderAfterExtractHint)),
        ) {
            *action = SettingsAction::Changed;
        }
    });
}

fn double_click_section(
    ui: &mut egui::Ui,
    p: &Palette,
    language: LanguageSetting,
    settings: &mut Settings,
    action: &mut SettingsAction,
) {
    section(ui, |ui| {
        section_title(ui, p, t(language, Key::DoubleClick));
        hint_label(ui, p, t(language, Key::DoubleClickHint));
        ui.add_space(16.0);
        choice(
            ui,
            p,
            t(language, Key::DefaultAction),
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
            None,
            |value| {
                settings.double_click.default_action = value;
                *action = SettingsAction::Changed;
            },
        );
        text_input(
            ui,
            p,
            &mut settings.double_click.params.destination,
            t(language, Key::Destination),
            t(language, Key::DestinationHint),
            action,
        );
        choice(
            ui,
            p,
            t(language, Key::DoubleClickConflict),
            settings.double_click.params.conflict,
            &conflict_choices(language),
            None,
            |value| {
                settings.double_click.params.conflict = value;
                *action = SettingsAction::Changed;
            },
        );
        choice(
            ui,
            p,
            t(language, Key::DoubleClickEncoding),
            settings.double_click.params.encoding,
            &encoding_choices(language),
            None,
            |value| {
                settings.double_click.params.encoding = value;
                *action = SettingsAction::Changed;
            },
        );
        if switch_row(
            ui,
            p,
            &mut settings.double_click.params.open_folder_after,
            t(language, Key::DoubleClickOpenFolder),
            None,
        ) {
            *action = SettingsAction::Changed;
        }
    });
}

fn shell_section(
    ui: &mut egui::Ui,
    p: &Palette,
    language: LanguageSetting,
    settings: &mut Settings,
    action: &mut SettingsAction,
) {
    section(ui, |ui| {
        section_title(ui, p, t(language, Key::ShellIntegration));
        if switch_row(
            ui,
            p,
            &mut settings.shell_context_menu,
            t(language, Key::ContextMenu),
            None,
        ) {
            *action = SettingsAction::Changed;
        }
        if switch_row(
            ui,
            p,
            &mut settings.file_associations,
            t(language, Key::FileAssociations),
            None,
        ) {
            *action = SettingsAction::Changed;
        }
        let registered = context_menu_registered();
        let stale = registered
            && zex_app::registered_context_menu_dll()
                .is_none_or(|registered| registered != current_shell_dll());
        ui.label(
            RichText::new(if stale {
                t(language, Key::ShellRegisteredStale)
            } else if registered {
                t(language, Key::ShellRegistered)
            } else {
                t(language, Key::ShellNotRegistered)
            })
            .size(11.5)
            .color(if stale { p.danger } else { p.text2 }),
        );
        ui.label(
            RichText::new(if zex_app::associations_registered() {
                t(language, Key::AssociationsRegistered)
            } else {
                t(language, Key::AssociationsNotRegistered)
            })
            .size(11.5)
            .color(p.text2),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(t(language, Key::RepairRegistration)).clicked() {
                *action = SettingsAction::RepairShell;
            }
            if ui.button(t(language, Key::OpenDefaultApps)).clicked() {
                *action = SettingsAction::OpenDefaultApps;
            }
            if ui.button(t(language, Key::DisableAllIntegration)).clicked() {
                *action = SettingsAction::DisableAllIntegration;
            }
        });
    });
}

fn about_section(ui: &mut egui::Ui, p: &Palette, language: LanguageSetting) {
    section(ui, |ui| {
        section_title(ui, p, t(language, Key::About));
        about_row(ui, p, t(language, Key::Version), env!("CARGO_PKG_VERSION"));
        about_row(ui, p, t(language, Key::License), "MIT OR Apache-2.0");
        about_link(
            ui,
            p,
            t(language, Key::Project),
            t(language, Key::ProjectLink),
            PROJECT_URL,
        );
    });
}

fn current_shell_dll() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.with_file_name(format!("zex-shell-win-{}.dll", env!("CARGO_PKG_VERSION")))
}

fn conflict_choices(language: LanguageSetting) -> [(ConflictSetting, &'static str); 2] {
    [
        (
            ConflictSetting::Overwrite,
            t(language, Key::ConflictOverwrite),
        ),
        (ConflictSetting::Skip, t(language, Key::ConflictSkip)),
    ]
}

fn encoding_choices(language: LanguageSetting) -> [(EncodingSetting, &'static str); 6] {
    [
        (EncodingSetting::Auto, t(language, Key::EncodingAuto)),
        (EncodingSetting::Utf8, t(language, Key::EncodingUtf8)),
        (EncodingSetting::Gbk, t(language, Key::EncodingGbk)),
        (EncodingSetting::Big5, t(language, Key::EncodingBig5)),
        (
            EncodingSetting::ShiftJis,
            t(language, Key::EncodingShiftJis),
        ),
        (EncodingSetting::Cp437, t(language, Key::EncodingCp437)),
    ]
}

/// 一个分区：上下各 18px。
fn section(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(SECTION_PADDING);
    contents(ui);
    ui.add_space(SECTION_PADDING);
}

/// 分区之间的 1px 分隔线，横跨 720px 正文宽度。
fn divider(ui: &mut egui::Ui, p: &Palette) {
    let width = ui.available_width().min(CONTENT_WIDTH);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.border));
}

/// 固定在顶部的返回栏。
fn show_header(
    ui: &mut egui::Ui,
    p: &Palette,
    language: LanguageSetting,
    action: &mut SettingsAction,
) {
    let width = ui.available_width();
    let top = ui.cursor().top();
    ui.allocate_ui_with_layout(
        egui::vec2(width, 56.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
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
    // 底线横跨整页，和原版 header 的 border-bottom 一致。
    ui.painter().hline(
        ui.max_rect().x_range(),
        top + 56.0,
        Stroke::new(1.0, p.border),
    );
}

/// 分区标题。
fn section_title(ui: &mut egui::Ui, p: &Palette, title: &str) {
    ui.label(RichText::new(title).size(13.0).strong().color(p.text));
    ui.add_space(14.0);
}

/// 说明小字。
fn hint_label(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(p.text2));
}

/// 一个选项组：标签在上（12px 次要色），7px 间距后是胶囊组，末尾 16px。
fn choice<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    p: &Palette,
    legend: &str,
    selected: T,
    options: &[(T, &str)],
    hint: Option<&str>,
    mut on_change: impl FnMut(T),
) {
    ui.label(RichText::new(legend).size(12.0).color(p.text2));
    ui.add_space(7.0);

    egui::Frame::default()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().button_padding = egui::vec2(14.0, 0.0);
            ui.horizontal(|ui| {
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
                    let clicked = ui
                        .scope(|ui| {
                            let visuals = ui.visuals_mut();
                            visuals.widgets.inactive.weak_bg_fill = base;
                            visuals.widgets.inactive.bg_fill = base;
                            visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                            visuals.widgets.hovered.weak_bg_fill = p.hover;
                            visuals.widgets.hovered.bg_fill = p.hover;
                            visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                            visuals.widgets.active.weak_bg_fill = p.hover;
                            visuals.widgets.active.bg_stroke = Stroke::NONE;
                            ui.add(
                                egui::Button::new(text)
                                    .frame(true)
                                    .min_size(egui::vec2(0.0, 28.0))
                                    .corner_radius(6),
                            )
                            .clicked()
                        })
                        .inner;
                    if clicked {
                        on_change(value);
                    }
                }
            });
        });

    if let Some(hint) = hint {
        ui.add_space(7.0);
        hint_label(ui, p, hint);
    }
    ui.add_space(16.0);
}

/// 开关行：文字在左、拨杆贴右，返回是否被切换。
fn switch_row(
    ui: &mut egui::Ui,
    p: &Palette,
    checked: &mut bool,
    label: &str,
    hint: Option<&str>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(label).size(13.0).color(p.text));
            if let Some(hint) = hint {
                hint_label(ui, p, hint);
            }
        });
        // 把拨杆推到行尾，对应 justify-content: space-between。
        let remaining = ui.available_width();
        if remaining > 38.0 {
            ui.add_space(remaining - 38.0);
        }
        if switch(ui, p, checked) {
            changed = true;
        }
    });
    changed
}

/// 圆角拨杆开关本身。
fn switch(ui: &mut egui::Ui, p: &Palette, checked: &mut bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(38.0, 22.0), Sense::click());
    let mut changed = false;
    if response.clicked() {
        *checked = !*checked;
        changed = true;
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let track_fill = if *checked { p.accent } else { p.track };
    ui.painter().rect_filled(rect, 999.0, track_fill);
    if !*checked {
        ui.painter().rect_stroke(
            rect,
            999.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
    }
    let thumb = egui::Rect::from_min_size(
        egui::pos2(
            rect.left() + 2.0 + 16.0 * if *checked { 1.0 } else { 0.0 },
            rect.top() + 2.0,
        ),
        egui::vec2(16.0, 16.0),
    );
    ui.painter().circle_filled(
        thumb.center(),
        thumb.height() / 2.0,
        if *checked { p.accent_contrast } else { p.panel },
    );
    changed
}

/// 细边框圆角输入框。
fn text_input(
    ui: &mut egui::Ui,
    p: &Palette,
    text: &mut String,
    legend: &str,
    hint: &str,
    action: &mut SettingsAction,
) {
    ui.label(RichText::new(legend).size(12.0).color(p.text2));
    ui.add_space(7.0);
    egui::Frame::default()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            if ui
                .add(
                    egui::TextEdit::singleline(text)
                        .font(FontId::proportional(13.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(ui.available_width()),
                )
                .changed()
            {
                *action = SettingsAction::Changed;
            }
        });
    if !hint.is_empty() {
        ui.add_space(7.0);
        hint_label(ui, p, hint);
    }
    ui.add_space(16.0);
}

/// 关于区一行：120px 标签列 + 24px 间距 + 值。
fn about_row(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    about_line(ui, p, label, |ui| {
        ui.label(RichText::new(value).size(12.5).color(p.text));
    });
}

/// 关于区的链接行。
fn about_link(ui: &mut egui::Ui, p: &Palette, label: &str, text: &str, url: &str) {
    about_line(ui, p, label, |ui| {
        let response = ui.add(
            egui::Label::new(RichText::new(text).size(12.5).color(p.accent)).sense(Sense::click()),
        );
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().hline(
                response.rect.x_range(),
                response.rect.bottom(),
                Stroke::new(1.0, p.accent),
            );
        }
        if response.clicked() {
            let _ = crate::jobs::open_url(url);
        }
    });
}

fn about_line(ui: &mut egui::Ui, p: &Palette, label: &str, value: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            egui::vec2(120.0, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.5).color(p.text2));
            },
        );
        ui.add_space(24.0);
        value(ui);
    });
    ui.add_space(10.0);
}

/// 返回按钮：细边框圆角，箭头 + 文字。
fn back_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    ui.spacing_mut().button_padding = egui::vec2(12.0, 0.0);
    ui.add(
        egui::Button::new(RichText::new(format!("← {label}")).size(13.0).color(p.text))
            .frame(true)
            .min_size(egui::vec2(0.0, 30.0))
            .corner_radius(6),
    )
}
