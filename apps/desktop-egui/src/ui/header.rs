//! 合并标题栏 + 工具栏，视觉对齐原 React UI。

use egui::{Align, Button, Color32, Layout, RichText, Sense, Stroke};
use zex_app::LanguageSetting;

use crate::i18n::{t, Key};
use crate::theme::{palette, Palette};
use crate::ui::icons;

/// 合并行的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderAction {
    None,
    Open,
    Extract,
    Compress,
    AddToArchive,
    Rename,
    Delete,
    Minimize,
    Maximize,
    Close,
}

/// 渲染合并行所需的只读状态。
pub struct HeaderState<'a> {
    pub brand: &'a str,
    pub language: LanguageSetting,
    pub archive_name: Option<&'a str>,
    pub can_open: bool,
    pub can_extract: bool,
    pub can_append: bool,
    /// 当前归档支持原地编辑（ZIP / 7z / TAR.GZ / TAR 且未加密、无任务）。
    pub can_edit: bool,
    pub has_selection: bool,
    pub edit_tooltip: Option<&'a str>,
}

/// 画出合并行并返回用户动作。
pub fn show_header(ui: &mut egui::Ui, state: &HeaderState<'_>) -> HeaderAction {
    let p = palette(ui.ctx());
    let mut action = HeaderAction::None;

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 52.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            // 品牌：27px 圆角方块 + 名称。
            let (mark_rect, _) = ui.allocate_exact_size(egui::vec2(27.0, 27.0), Sense::hover());
            ui.painter().rect_filled(mark_rect, 7.0, p.accent);
            icons::paint_archive_mark(ui.painter(), mark_rect.shrink(6.0), p.accent_contrast);
            ui.add_space(2.0);
            let brand = ui.add(
                egui::Label::new(RichText::new(state.brand).size(14.0).strong().color(p.text))
                    .sense(Sense::drag()),
            );
            begin_window_drag(&brand);
            ui.add_space(8.0);

            if zx_button(ui, &p, t(state.language, Key::Open), false, state.can_open).clicked() {
                action = HeaderAction::Open;
            }
            if zx_button(
                ui,
                &p,
                t(state.language, Key::Extract),
                true,
                state.can_extract,
            )
            .clicked()
            {
                action = HeaderAction::Extract;
            }
            if zx_button(ui, &p, t(state.language, Key::Compress), false, true).clicked() {
                action = HeaderAction::Compress;
            }
            let append = zx_button(ui, &p, t(state.language, Key::Add), false, state.can_append);
            if append.clicked() {
                action = HeaderAction::AddToArchive;
            } else if !state.can_append {
                append.on_hover_text(t(state.language, Key::AppendUnsupported));
            }
            let edit_enabled = state.can_edit && state.has_selection;
            let rename = zx_button(ui, &p, t(state.language, Key::Rename), false, edit_enabled);
            if rename.clicked() {
                action = HeaderAction::Rename;
            } else if let Some(tooltip) = state.edit_tooltip {
                rename.on_hover_text(tooltip);
            }
            let delete = zx_button(ui, &p, t(state.language, Key::Delete), false, edit_enabled);
            if delete.clicked() {
                action = HeaderAction::Delete;
            } else if let Some(tooltip) = state.edit_tooltip {
                delete.on_hover_text(tooltip);
            }

            if let Some(name) = state.archive_name {
                ui.add_space(8.0);
                let title = ui.add(
                    egui::Label::new(RichText::new(name).size(12.5).color(p.text2))
                        .sense(Sense::drag()),
                );
                begin_window_drag(&title);
            }

            // 标题与窗口按钮之间的空白是拖拽区。
            let controls_width = 46.0 * 3.0;
            let drag_width = (ui.available_width() - controls_width).max(0.0);
            let (_drag_rect, drag_response) =
                ui.allocate_exact_size(egui::vec2(drag_width, 52.0), Sense::drag());
            begin_window_drag(&drag_response);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if window_button(ui, &p, WindowGlyph::Close).clicked() {
                    action = HeaderAction::Close;
                }
                if window_button(ui, &p, WindowGlyph::Maximize).clicked() {
                    action = HeaderAction::Maximize;
                }
                if window_button(ui, &p, WindowGlyph::Minimize).clicked() {
                    action = HeaderAction::Minimize;
                }
            });
        },
    );

    action
}

/// 无边框窗口的原生拖动：释放鼠标捕获后发送 `WM_NCLBUTTONDOWN` + `HTCAPTION`。
pub(crate) fn begin_window_drag(response: &egui::Response) {
    if !response.drag_started() {
        return;
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, ReleaseCapture};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SendMessageW, HTCAPTION, WM_NCLBUTTONDOWN,
        };

        unsafe {
            ReleaseCapture();
            SendMessageW(GetActiveWindow(), WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        }
    }
}

/// 原 UI 的 `.zx-button`：30px 高、1px 边框、6px 圆角。
fn zx_button(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    primary: bool,
    enabled: bool,
) -> egui::Response {
    let (base, hover, pressed, text, stroke) = if primary {
        (
            p.accent,
            p.accent_hover,
            p.accent_hover,
            p.accent_contrast,
            Stroke::NONE,
        )
    } else {
        (
            Color32::TRANSPARENT,
            p.hover,
            p.accent_soft,
            p.text,
            Stroke::new(1.0, p.border),
        )
    };

    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.weak_bg_fill = base;
        visuals.widgets.inactive.bg_fill = base;
        visuals.widgets.inactive.bg_stroke = stroke;
        visuals.widgets.hovered.weak_bg_fill = hover;
        visuals.widgets.hovered.bg_fill = hover;
        visuals.widgets.hovered.bg_stroke = stroke;
        visuals.widgets.active.weak_bg_fill = pressed;
        visuals.widgets.active.bg_fill = pressed;
        visuals.widgets.active.bg_stroke = stroke;

        ui.add_enabled(
            enabled,
            Button::new(RichText::new(label).size(13.0).color(text))
                .min_size(egui::vec2(0.0, 30.0))
                .corner_radius(6),
        )
    })
    .inner
}

/// 窗口按钮的三种图形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowGlyph {
    Minimize,
    Maximize,
    Close,
}

/// 46px 宽的窗口按钮，铺满合并行高度。
fn window_button(ui: &mut egui::Ui, p: &Palette, glyph: WindowGlyph) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(46.0, 52.0), Sense::click());
    let close = glyph == WindowGlyph::Close;
    let color = if response.hovered() {
        if close {
            Color32::WHITE
        } else {
            p.text
        }
    } else {
        p.text2
    };
    if response.hovered() {
        let fill = if close { p.danger } else { p.hover };
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    match glyph {
        WindowGlyph::Minimize => icons::paint_minimize(ui.painter(), rect, color),
        WindowGlyph::Maximize => icons::paint_maximize(ui.painter(), rect, color),
        WindowGlyph::Close => icons::paint_close(ui.painter(), rect, color),
    }
    response
}
