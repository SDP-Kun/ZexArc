//! 表格行的右键菜单。

use egui::{Id, LayerId, Pos2, RichText};

use crate::theme::palette;

/// 在指定屏幕位置画出上下文菜单；返回被点中的项下标。
pub fn show_context_menu(
    ctx: &egui::Context,
    position: Pos2,
    items: &[(&str, usize)],
) -> Option<usize> {
    let p = palette(ctx);
    let mut chosen = None;

    egui::Popup::new(
        Id::unique("zx-context-menu"),
        ctx.clone(),
        position,
        LayerId::background(),
    )
    .show(|ui| {
        ui.set_min_width(160.0);
        ui.set_min_height(0.0);
        for &(label, index) in items {
            let clicked = ui
                .add(
                    egui::Button::new(RichText::new(label).size(12.5).color(p.text))
                        .corner_radius(4)
                        .min_size(egui::vec2(0.0, 30.0)),
                )
                .clicked();
            if clicked {
                chosen = Some(index);
            }
        }
    });

    chosen
}
