//! 浏览器视图的路径面包屑。

use egui::{Layout, RichText, Sense};

use crate::theme::{palette, Palette};

/// 画出可点击的路径面包屑；返回点击的目标路径（`None` 表示没有点击）。
pub fn show_breadcrumbs(
    ui: &mut egui::Ui,
    archive_name: &str,
    current_dir: &str,
) -> Option<String> {
    let p = palette(ui.ctx());
    let segments: Vec<&str> = current_dir
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let mut navigate: Option<String> = None;

    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, 36.0),
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;

                crumb(ui, p, archive_name, p.accent, true, || {
                    navigate = Some(String::new());
                });

                for (index, &segment) in segments.iter().enumerate() {
                    ui.label(RichText::new("›").size(12.0).color(p.text2));
                    let is_current = index == segments.len() - 1;
                    crumb(
                        ui,
                        p,
                        segment,
                        if is_current { p.text } else { p.text2 },
                        is_current,
                        || {
                            navigate = Some(segments[..=index].join("/"));
                        },
                    );
                }
            });
        },
    );

    navigate
}

fn crumb(
    ui: &mut egui::Ui,
    p: Palette,
    text: &str,
    color: egui::Color32,
    current: bool,
    on_click: impl FnOnce(),
) {
    let mut text = RichText::new(text).size(12.5).color(color);
    if current {
        text = text.strong();
    }
    let response = ui
        .add(egui::Label::new(text).sense(Sense::click()))
        .on_hover_text("点击切换目录");
    if response.hovered() {
        ui.painter()
            .rect_filled(response.rect.expand(4.0), 5.0, p.hover);
    }
    if response.clicked() {
        on_click();
    }
}
