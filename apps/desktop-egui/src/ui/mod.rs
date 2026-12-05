pub mod breadcrumbs;
pub mod compress_dialog;
pub mod context_menu;
pub mod dialogs;
pub mod file_table;
pub mod header;
pub mod icons;
pub mod progress;
pub mod settings;
pub mod status_bar;
pub mod tree;

/// 任务窗只显示对话框本身：按对话框尺寸调整窗口并居中，不留背景。
pub(crate) fn fit_task_window(ctx: &egui::Context, size: egui::Vec2) {
    let current = ctx.viewport_rect().size();
    if (size - current).length() <= 2.0 {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    if let Some(monitor) = ctx.input(|input| input.viewport().monitor_size) {
        let position = ((monitor - size) / 2.0).max(egui::Vec2::ZERO);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            position.x, position.y,
        )));
    }
    ctx.request_repaint();
}

/// 把字节数格式化成紧凑的展示文本。
pub fn format_bytes(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes else {
        return "—".to_owned();
    };
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        value /= 1024.0;
        unit = next;
        if value < 1024.0 {
            break;
        }
    }
    format!("{value:.1} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_with_units() {
        assert_eq!(format_bytes(Some(0)), "0 B");
        assert_eq!(format_bytes(Some(1023)), "1023 B");
        assert_eq!(format_bytes(Some(1024)), "1.0 KB");
        assert_eq!(format_bytes(Some(1024 * 1024)), "1.0 MB");
        assert_eq!(format_bytes(None), "—");
    }
}
