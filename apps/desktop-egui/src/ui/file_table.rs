//! 虚拟化文件表，视觉对齐原 React UI。

use std::collections::HashSet;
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

/// 当前目录的直接子项；缺失的目录条目会从更深路径补出来。
pub fn entries_in_dir(entries: &[Entry], dir: &str) -> Vec<Entry> {
    let mut result = Vec::new();
    let mut seen_dirs = HashSet::new();

    for entry in entries {
        let path = entry.path.as_str();
        let rest = if dir.is_empty() {
            path
        } else if let Some(rest) = path
            .strip_prefix(dir)
            .and_then(|rest| rest.strip_prefix('/'))
        {
            rest
        } else {
            continue;
        };

        if rest.is_empty() {
            continue;
        }

        if let Some((child, _)) = rest.split_once('/') {
            let child_path = if dir.is_empty() {
                child.to_owned()
            } else {
                format!("{dir}/{child}")
            };
            if seen_dirs.insert(child_path.clone()) {
                result.push(Entry {
                    path: zex_core::ArcPath::parse(&child_path)
                        .expect("child path comes from a validated archive path"),
                    size: None,
                    compressed: None,
                    mtime: None,
                    mtime_kind: zex_core::MtimeKind::Unix,
                    is_dir: true,
                    encrypted: false,
                });
            }
        } else {
            if entry.is_dir && !seen_dirs.insert(path.to_owned()) {
                continue;
            }
            result.push(entry.clone());
        }
    }

    result
}

/// 文件表里的激活动作。
pub enum TableActivation {
    Open(String),
    Up,
    /// 开始拖动某个条目，payload 是该条目的归档内路径。
    DragStarted(String),
    /// 右键菜单：光标下的条目路径。
    ContextMenu {
        path: String,
    },
}

/// 当前目录的父目录；根目录返回空串。
pub fn parent_dir(dir: &str) -> String {
    match dir.rsplit_once('/') {
        Some((parent, _)) => parent.to_owned(),
        None => String::new(),
    }
}

/// 只显示条目自身的名字，不展开为 `docs/a.txt`。
fn display_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// 画出文件表；返回被双击的条目。
pub fn show_file_table(
    ui: &mut egui::Ui,
    entries: &[Entry],
    current_dir: &str,
    selected: &mut Option<String>,
) -> Option<TableActivation> {
    let p = palette(ui.ctx());
    let ctx = ui.ctx().clone();
    let has_parent = !current_dir.is_empty();
    let row_count = entries.len() + usize::from(has_parent);
    let mut activated = None;
    let fixed_columns = 560.0;
    let name_width = (ui.available_width() - fixed_columns).max(180.0);
    let sep_counter = std::cell::Cell::new(0);
    let mut drag_rows: Vec<(String, egui::Rect)> = Vec::new();

    ui.scope(|ui| {
        // 表格主体不画列分隔线；表头由我们自己按列位置补画。
        let visuals = ui.visuals_mut();
        visuals.table.column_stroke = egui::Stroke::NONE;
        visuals.table.resize_stroke = Some(egui::Stroke::new(1.0, Color32::TRANSPARENT));

        TableBuilder::new(ui)
            .resizable(true)
            .striped(false)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(name_width).at_least(180.0).clip(true))
            .column(Column::auto().at_least(84.0))
            .column(Column::auto().at_least(84.0))
            .column(Column::auto().at_least(104.0))
            .column(Column::auto().at_least(116.0))
            .header(28.0, |mut header| {
                header.col(|ui| {
                    ui.add_space(26.0);
                    ui.label(RichText::new("名称").size(11.0).strong().color(p.text2));
                    draw_header_separator(ui, &sep_counter, p.border);
                });
                header.col(|ui| {
                    right_label(ui, "大小", p.text2, 11.0);
                    draw_header_separator(ui, &sep_counter, p.border);
                });
                header.col(|ui| {
                    right_label(ui, "压缩后", p.text2, 11.0);
                    draw_header_separator(ui, &sep_counter, p.border);
                });
                header.col(|ui| {
                    right_label(ui, "压缩率", p.text2, 11.0);
                    draw_header_separator(ui, &sep_counter, p.border);
                });
                header.col(|ui| {
                    right_label(ui, "修改时间", p.text2, 11.0);
                });
            })
            .body(|body| {
                body.rows(32.0, row_count, |mut row| {
                    let index = row.index();

                    // 第一行固定是「向上一层」。
                    if has_parent && index == 0 {
                        let (r0, _) = row.col(|ui| {
                            ui.add_space(2.0);
                            let (icon_rect, _) =
                                ui.allocate_exact_size(egui::vec2(15.0, 15.0), Sense::hover());
                            icons::paint_folder(ui.painter(), icon_rect, p.text2);
                            ui.add_space(6.0);
                            ui.label(RichText::new("..").size(13.0).color(p.text));
                        });
                        let (r1, _) = row.col(|_| {});
                        let (r2, _) = row.col(|_| {});
                        let (r3, _) = row.col(|_| {});
                        let (r4, _) = row.col(|_| {});
                        let row_rect = r0.union(r1).union(r2).union(r3).union(r4);
                        if row_hit(&ctx, row_rect).1 {
                            activated = Some(TableActivation::Up);
                        }
                        return;
                    }

                    let entry = &entries[index - usize::from(has_parent)];
                    let is_selected = selected.as_deref() == Some(entry.path.as_str());
                    row.set_selected(is_selected);

                    let (r0, _) = row.col(|ui| {
                        ui.add_space(2.0);
                        let (icon_rect, _) =
                            ui.allocate_exact_size(egui::vec2(15.0, 15.0), Sense::hover());
                        if entry.is_dir {
                            icons::paint_folder(ui.painter(), icon_rect, p.text2);
                        } else {
                            icons::paint_file(ui.painter(), icon_rect, p.text2);
                        }
                        ui.add_space(6.0);
                        let name = display_name(entry.path.as_str());
                        let name = if entry.is_dir {
                            format!("{name}/")
                        } else {
                            name.to_owned()
                        };
                        let text = if entry.is_dir {
                            RichText::new(name).size(13.0).strong().color(p.text)
                        } else {
                            RichText::new(name).size(13.0).color(p.text)
                        };
                        ui.label(text);
                    });
                    let (r1, _) =
                        row.col(|ui| right_label(ui, &format_bytes(entry.size), p.text2, 12.0));
                    let (r2, _) = row
                        .col(|ui| right_label(ui, &format_bytes(entry.compressed), p.text2, 12.0));
                    let (r3, _) = row.col(|ui| ratio_cell(ui, entry, p.track, p.accent, p.text2));
                    let (r4, _) = row.col(|ui| {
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

                    let row_rect = r0.union(r1).union(r2).union(r3).union(r4);
                    drag_rows.push((entry.path.as_str().to_owned(), row_rect));
                    let (clicked, double_clicked, context) = row_hit(&ctx, row_rect);
                    if context {
                        activated = Some(TableActivation::ContextMenu {
                            path: entry.path.as_str().to_owned(),
                        });
                    }
                    if clicked {
                        *selected = Some(entry.path.as_str().to_owned());
                    }
                    if double_clicked {
                        activated = Some(TableActivation::Open(entry.path.as_str().to_owned()));
                    }
                });
            });
    });

    // 表格绘制完成后再登记整行拖拽，避免 TableBuilder 的可变借用冲突。
    for (path, rect) in drag_rows {
        let response = ui
            .interact(
                rect,
                ui.scope_id().with(("zx-file-row", path.as_str())),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::Grab);
        response.dnd_set_drag_payload(path.clone());
        if response.drag_started() {
            activated = Some(TableActivation::DragStarted(path));
        }
    }

    activated
}

fn right_label(ui: &mut egui::Ui, text: &str, color: Color32, size: f32) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(RichText::new(text).size(size).color(color));
    });
}

/// 在表头单元格右侧补一条列分隔线；最后一列不画。
fn draw_header_separator(ui: &mut egui::Ui, counter: &std::cell::Cell<usize>, border: Color32) {
    let index = counter.get();
    counter.set(index + 1);
    if index >= 4 {
        return;
    }
    let rect = ui.max_rect();
    ui.painter().line_segment(
        [
            egui::pos2(rect.right(), rect.top()),
            egui::pos2(rect.right(), rect.bottom()),
        ],
        egui::Stroke::new(1.0, border),
    );
}

/// 按行矩形和当前指针位置判断单击/双击/右键，不依赖单元格内的交互层级。
fn row_hit(ctx: &egui::Context, rect: egui::Rect) -> (bool, bool, bool) {
    let Some(pointer) = ctx.pointer_latest_pos() else {
        return (false, false, false);
    };
    if !rect.contains(pointer) {
        return (false, false, false);
    }
    ctx.input(|input| {
        (
            input.pointer.button_clicked(egui::PointerButton::Primary),
            input
                .pointer
                .button_double_clicked(egui::PointerButton::Primary),
            input.pointer.button_pressed(egui::PointerButton::Secondary),
        )
    })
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
            .iter()
            .map(|entry| entry.path.as_str().to_owned())
            .collect();
        assert_eq!(root, vec!["docs", "readme.txt"]);

        let docs: Vec<_> = entries_in_dir(&entries, "docs")
            .iter()
            .map(|entry| entry.path.as_str().to_owned())
            .collect();
        assert_eq!(docs, vec!["docs/a.txt", "docs/nested"]);
    }

    #[test]
    fn moves_to_the_parent_directory() {
        assert_eq!(parent_dir("docs/nested"), "docs");
        assert_eq!(parent_dir("docs"), "");
        assert_eq!(parent_dir(""), "");
    }

    #[test]
    fn shows_only_the_entry_name() {
        assert_eq!(display_name("docs/a.txt"), "a.txt");
        assert_eq!(display_name("readme.txt"), "readme.txt");
    }

    #[test]
    fn dragging_a_row_reports_drag_started_and_sets_payload() {
        let entries = vec![entry("a.txt", false)];
        let ctx = egui::Context::default();
        let mut selected = None;
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 400.0),
                )),
                events,
                ..Default::default()
            };
            let mut activation = None;
            let output = ctx.run_ui(input, |ui| {
                activation = show_file_table(ui, &entries, "", &mut selected);
            });
            output.drop_without_applying_deltas();
            activation
        };

        frame(Vec::new());
        frame(Vec::new());
        let start = egui::pos2(200.0, 50.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(start), button(start, true)]);
        let activation = frame(vec![egui::Event::PointerMoved(
            start + egui::vec2(40.0, 0.0),
        )]);

        assert!(matches!(
            activation,
            Some(TableActivation::DragStarted(path)) if path == "a.txt"
        ));
        assert_eq!(
            egui::DragAndDrop::payload::<String>(&ctx).as_deref(),
            Some(&"a.txt".to_owned())
        );
    }
}
