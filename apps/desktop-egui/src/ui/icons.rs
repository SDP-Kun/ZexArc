//! 线条图标，形状对齐原 React UI 的 SVG。

use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};

/// 画整个品牌标记（方盒 + 盖子 + 锁扣）。
pub fn paint_archive_mark(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.35, color);
    let r = |x: f32, y: f32| {
        Pos2::new(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };

    painter.rect_stroke(
        Rect::from_min_max(r(0.14, 0.33), r(0.86, 0.86)),
        1.0,
        stroke,
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        Rect::from_min_max(r(0.09, 0.14), r(0.91, 0.33)),
        1.0,
        stroke,
        StrokeKind::Inside,
    );
    painter.rect_filled(Rect::from_min_max(r(0.44, 0.50), r(0.56, 0.65)), 0.5, color);
}

/// 文件夹轮廓。
pub fn paint_folder(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let r = |x: f32, y: f32| {
        Pos2::new(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };
    painter.line_segment([r(0.11, 0.29), r(0.42, 0.29)], stroke);
    painter.line_segment([r(0.42, 0.29), r(0.52, 0.40)], stroke);
    painter.line_segment([r(0.52, 0.40), r(0.88, 0.40)], stroke);
    painter.line_segment([r(0.88, 0.40), r(0.88, 0.80)], stroke);
    painter.line_segment([r(0.88, 0.80), r(0.11, 0.80)], stroke);
    painter.line_segment([r(0.11, 0.80), r(0.11, 0.29)], stroke);
}

/// 文件轮廓（右上角折角）。
pub fn paint_file(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let r = |x: f32, y: f32| {
        Pos2::new(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };
    painter.line_segment([r(0.25, 0.14), r(0.62, 0.14)], stroke);
    painter.line_segment([r(0.62, 0.14), r(0.78, 0.32)], stroke);
    painter.line_segment([r(0.78, 0.32), r(0.78, 0.86)], stroke);
    painter.line_segment([r(0.78, 0.86), r(0.25, 0.86)], stroke);
    painter.line_segment([r(0.25, 0.86), r(0.25, 0.14)], stroke);
    painter.line_segment([r(0.62, 0.14), r(0.62, 0.32)], stroke);
    painter.line_segment([r(0.62, 0.32), r(0.78, 0.32)], stroke);
}

/// 最小化：一条横线。
pub fn paint_minimize(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    let c = rect.center();
    painter.line_segment(
        [
            Pos2::new(c.x - 4.0, c.y + 0.5),
            Pos2::new(c.x + 4.0, c.y + 0.5),
        ],
        stroke,
    );
}

/// 最大化：空心方框。
pub fn paint_maximize(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    let c = rect.center();
    painter.rect_stroke(
        Rect::from_center_size(c, egui::vec2(8.0, 8.0)),
        0.5,
        stroke,
        StrokeKind::Inside,
    );
}

/// 关闭：两条对角线。
pub fn paint_close(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    let c = rect.center();
    painter.line_segment(
        [
            Pos2::new(c.x - 4.0, c.y - 4.0),
            Pos2::new(c.x + 4.0, c.y + 4.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(c.x + 4.0, c.y - 4.0),
            Pos2::new(c.x - 4.0, c.y + 4.0),
        ],
        stroke,
    );
}

/// 齿轮（设置）。
pub fn paint_gear(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.30;
    painter.circle_stroke(center, radius, stroke);
    painter.circle_stroke(center, radius * 0.42, stroke);
    for index in 0..8 {
        let angle = index as f32 * std::f32::consts::TAU / 8.0;
        let inner = radius * 1.28;
        let outer = radius * 1.75;
        painter.line_segment(
            [
                center + egui::vec2(angle.cos(), angle.sin()) * inner,
                center + egui::vec2(angle.cos(), angle.sin()) * outer,
            ],
            stroke,
        );
    }
}

/// 小三角（树展开/折叠）。
pub fn paint_twisty(painter: &Painter, rect: Rect, open: bool, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let c = rect.center();
    if open {
        painter.line_segment(
            [Pos2::new(c.x - 3.0, c.y - 1.5), Pos2::new(c.x, c.y + 2.0)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x, c.y + 2.0), Pos2::new(c.x + 3.0, c.y - 1.5)],
            stroke,
        );
    } else {
        painter.line_segment(
            [Pos2::new(c.x - 1.5, c.y - 3.0), Pos2::new(c.x + 2.0, c.y)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x + 2.0, c.y), Pos2::new(c.x - 1.5, c.y + 3.0)],
            stroke,
        );
    }
}
