//! 浏览器视图的路径面包屑。

use egui::{Align, Layout, RichText, Sense};

use crate::theme::palette;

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

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 36.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(2.0);
            let root_response = ui
                .allocate_exact_size(egui::vec2(30.0, 26.0), Sense::click())
                .1
                .on_hover_text(archive_name);
            if root_response.clicked() {
                navigate = Some(String::new());
            }
            ui.label(
                RichText::new(archive_name)
                    .size(12.5)
                    .color(p.accent)
                    .strong(),
            );

            for (index, &segment) in segments.iter().enumerate() {
                ui.add_space(4.0);
                ui.label(RichText::new("›").size(12.0).color(p.text2));
                ui.add_space(4.0);

                let is_current = index == segments.len() - 1;
                let (_, response) = ui.allocate_exact_size(egui::vec2(30.0, 26.0), Sense::click());
                let response = response.on_hover_text(segment);
                if response.clicked() {
                    let target = segments[..=index].join("/");
                    navigate = Some(target);
                }
                let color = if is_current { p.accent } else { p.text2 };
                let mut text = RichText::new(segment).size(12.5).color(color);
                if is_current {
                    text = text.strong();
                }
                ui.label(text);
            }
        },
    );

    navigate
}
