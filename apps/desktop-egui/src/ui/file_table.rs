//! 虚拟化文件表。

use std::ops::Range;

use egui_extras::{Column, TableBuilder};
use zex_core::Entry;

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
    let mut activated = None;

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::remainder().at_least(180.0))
        .column(Column::auto().at_least(80.0))
        .column(Column::auto().at_least(80.0))
        .column(Column::auto().at_least(80.0))
        .column(Column::auto().at_least(130.0))
        .header(22.0, |mut header| {
            header.col(|ui| {
                ui.strong("名称");
            });
            header.col(|ui| {
                ui.strong("大小");
            });
            header.col(|ui| {
                ui.strong("压缩后");
            });
            header.col(|ui| {
                ui.strong("压缩率");
            });
            header.col(|ui| {
                ui.strong("修改时间");
            });
        })
        .body(|body| {
            body.rows(22.0, entries.len(), |mut row| {
                let entry = entries[row.index()];
                let is_selected = selected.as_deref() == Some(entry.path.as_str());

                row.col(|ui| {
                    let label = if entry.is_dir {
                        format!("{}/", entry.path.as_str())
                    } else {
                        entry.path.as_str().to_owned()
                    };
                    let response = ui.selectable_label(is_selected, label);
                    if response.clicked() {
                        *selected = Some(entry.path.as_str().to_owned());
                    }
                    if response.double_clicked() {
                        activated = Some(entry.path.as_str().to_owned());
                    }
                });
                row.col(|ui| {
                    ui.label(format_bytes(entry.size));
                });
                row.col(|ui| {
                    ui.label(format_bytes(entry.compressed));
                });
                row.col(|ui| {
                    ui.label(match (entry.size, entry.compressed) {
                        (Some(size), Some(compressed)) if compressed > 0 => {
                            format!("{:.0}%", size as f64 / compressed as f64 * 100.0)
                        }
                        _ => "—".to_owned(),
                    });
                });
                row.col(|ui| {
                    ui.label(match entry.mtime {
                        Some(seconds) => format_timestamp(seconds, entry.mtime_kind),
                        None => "—".to_owned(),
                    });
                });
            });
        });

    activated
}

/// 时间戳格式化；`WallClock` 表示无时区的本地墙钟。
fn format_timestamp(seconds: i64, kind: zex_core::MtimeKind) -> String {
    let _ = kind;
    // 先简单显示 Unix 秒数，Task 11 验收前可换成 `time` crate 的本地时间。
    format!("{seconds}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use zex_core::{ArcPath, MtimeKind};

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
