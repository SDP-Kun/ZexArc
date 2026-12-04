//! 虚拟化文件表，视觉对齐原 React UI。

use std::ops::Range;

use egui::{Align, Color32, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use zex_core::{Entry, MtimeKind};

use crate::theme::palette;
use crate::ui::icons;

use super::format_bytes;

/// 计算当前可视行区间（用于测试与自定义绘制）。
#[allow(dead_code)] // 目前仅测试使用；自定义绘制时会接入
pub fn visible_range(
    scroll_top: f32,
    row_height: f32,
    viewport_height: f32,
    len: usize,
) -> Range<usize> {
    if row_height <= 0.0 || len == 0 {
        return 0..0;
    }
    let first = (scroll_top / row_height).floor().max(0.0) as usize;
    let visible = (viewport_height / row_height).ceil() as usize + 1;
    let first = first.min(len);
    let end = (first + visible).min(len);
    first..end
}

/// 当前目录的直接子项（目录条目与文件条目）。
pub fn entries_in_dir<'a>(entries: &'a [Entry], dir: &str) -> Vec<&'a Entry> {
    entries
        .iter()
        .filter(|entry| {
            let path = entry.path.as_str();
            if dir.is_empty() {
                !path.contains('/')
            } else {
                path.strip_prefix(dir)
                    .is_some_and(|rest| rest.starts_with('/') && !rest[1..].contains('/'))
            }
        })
        .collect()
}

/// 画出文件表；返回被双击的条目路径。
pub fn show_file_table(
    ui: &mut egui::Ui,
    entries: &[&Entry],
    selected: &mut Option<String>,
) -> Option<String> {
    let p = palette(ui.ctx());
    let mut activated = None;

    TableBuilder::new(ui)
        .striped(false)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(260.0).at_least(180.0).clip(true))
        .column(Column::auto().at_least(84.0))
        .column(Column::auto().at_least(84.0))
        .column(Column::auto().at_least(104.0))
        .column(Column::auto().at_least(116.0))
        .header(28.0, |mut header| {
            header.col(|ui| {
                ui.add_space(26.0);
                ui.label(RichText::new("名称").size(11.0).strong().color(p.text2));
            });
            header.col(|ui| {
                right_label(ui, "大小", p.text2, 11.0);
            });
            header.col(|ui| {
                right_label(ui, "压缩后", p.text2, 11.0);
            });
            header.col(|ui| {
                right_label(ui, "压缩率", p.text2, 11.0);
            });
            header.col(|ui| {
                right_label(ui, "修改时间", p.text2, 11.0);
            });
        })
        .body(|body| {
            body.rows(32.0, entries.len(), |mut row| {
                let entry = entries[row.index()];
                let is_selected = selected.as_deref() == Some(entry.path.as_str());

                row.col(|ui| {
                    ui.add_space(2.0);
                    let (icon_rect, _) =
                        ui.allocate_exact_size(egui::vec2(15.0, 15.0), Sense::hover());
                    if entry.is_dir {
                        icons::paint_folder(ui.painter(), icon_rect, p.text2);
                    } else {
                        icons::paint_file(ui.painter(), icon_rect, p.text2);
                    }
                    ui.add_space(6.0);
                    let name = if entry.is_dir {
                        RichText::new(entry.path.as_str())
                            .size(13.0)
                            .strong()
                            .color(p.text)
                    } else {
                        RichText::new(entry.path.as_str()).size(13.0).color(p.text)
                    };
                    let response = ui.selectable_label(is_selected, name);
                    if response.clicked() {
                        *selected = Some(entry.path.as_str().to_owned());
                    }
                    if response.double_clicked() {
                        activated = Some(entry.path.as_str().to_owned());
                    }
                });
                row.col(|ui| {
                    right_label(ui, &format_bytes(entry.size), p.text2, 12.0);
                });
                row.col(|ui| {
                    right_label(ui, &format_bytes(entry.compressed), p.text2, 12.0);
                });
                row.col(|ui| {
                    ratio_cell(ui, entry, p.track, p.accent, p.text2);
                });
                row.col(|ui| {
                    right_label(
                        ui,
                        &entry
                            .mtime
                            .map(|seconds| format_timestamp(seconds, entry.mtime_kind))
                            .unwrap_or_else(|| "—".to_owned()),
                        p.text2,
                        12.0,
                    );
                });
            });
        });

    activated
}

fn right_label(ui: &mut egui::Ui, text: &str, color: Color32, size: f32) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(RichText::new(text).size(size).color(color));
    });
}

/// 40×3 的压缩率条 + 百分比。
fn ratio_cell(ui: &mut egui::Ui, entry: &Entry, track: Color32, accent: Color32, text: Color32) {
    let Some((size, compressed)) = entry.size.zip(entry.compressed) else {
        right_label(ui, "—", text, 12.0);
        return;
    };
    let ratio = if compressed == 0 {
        0.0
    } else {
        (size as f32 / compressed as f32).min(1.0)
    };
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(
            RichText::new(format!("{:.0}%", ratio * 100.0))
                .size(12.0)
                .color(text),
        );
        ui.add_space(7.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 3.0), Sense::hover());
        ui.painter().rect_filled(rect, 2.0, track);
        if ratio > 0.0 {
            let filled = egui::Rect::from_min_size(
                rect.min,
                egui::vec2(rect.width() * ratio, rect.height()),
            );
            ui.painter().rect_filled(filled, 2.0, accent);
        }
    });
}

/// 时间戳格式化；`WallClock` 按 UTC 展示，避免叠加本机时区。
fn format_timestamp(seconds: i64, kind: MtimeKind) -> String {
    let _ = kind;
    let Ok(value) = time::OffsetDateTime::from_unix_timestamp(seconds) else {
        return seconds.to_string();
    };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        value.year(),
        u8::from(value.month()),
        value.day(),
        value.hour(),
        value.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use zex_core::ArcPath;

    fn entry(path: &str, is_dir: bool) -> Entry {
        Entry {
            path: ArcPath::parse(path).unwrap(),
            size: None,
            compressed: None,
            mtime: None,
            mtime_kind: MtimeKind::Unix,
            is_dir,
            encrypted: false,
        }
    }

    #[test]
    fn visible_range_covers_only_viewport_rows() {
        assert_eq!(visible_range(0.0, 22.0, 220.0, 10_000), 0..11);
        assert_eq!(visible_range(220.0, 22.0, 220.0, 10_000), 10..21);
        assert_eq!(visible_range(0.0, 22.0, 220.0, 0), 0..0);
    }

    #[test]
    fn lists_only_direct_children_of_the_current_directory() {
        let entries = vec![
            entry("docs", true),
            entry("docs/a.txt", false),
            entry("docs/nested", true),
            entry("docs/nested/b.txt", false),
            entry("readme.txt", false),
        ];

        let root: Vec<_> = entries_in_dir(&entries, "")
            .into_iter()
            .map(|entry| entry.path.as_str())
            .collect();
        assert_eq!(root, vec!["docs", "readme.txt"]);

        let docs: Vec<_> = entries_in_dir(&entries, "docs")
            .into_iter()
            .map(|entry| entry.path.as_str())
            .collect();
        assert_eq!(docs, vec!["docs/a.txt", "docs/nested"]);
    }
}
