//! 目录树：扁平节点 + 展开集合，避免递归借用。

use std::collections::HashSet;

use zex_core::Entry;

/// 树中的一个节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    pub name: String,
    pub path: String,
    pub depth: usize,
    pub is_dir: bool,
}

/// 构建目录树：根节点是打开的压缩包，下面只包含目录。
pub fn build_tree(entries: &[Entry], archive_name: &str) -> Vec<TreeNode> {
    let mut nodes = vec![TreeNode {
        name: archive_name.to_owned(),
        path: String::new(),
        depth: 0,
        is_dir: true,
    }];
    let mut seen_dirs = HashSet::new();

    for entry in entries {
        let path = entry.path.as_str();
        let parts: Vec<&str> = path.split('/').collect();
        // 文件只贡献它所在的目录链；文件本身不进树。
        let dir_count = if entry.is_dir {
            parts.len()
        } else {
            parts.len().saturating_sub(1)
        };
        for (index, part) in parts[..dir_count].iter().enumerate() {
            let node_path = parts[..=index].join("/");
            if seen_dirs.insert(node_path.clone()) {
                nodes.push(TreeNode {
                    name: (*part).to_owned(),
                    path: node_path,
                    depth: index + 1,
                    is_dir: true,
                });
            }
        }
    }

    nodes
}

/// 按展开状态过滤出应显示的节点（折叠目录的子项不显示）。
pub fn visible_nodes<'a>(nodes: &'a [TreeNode], expanded: &HashSet<String>) -> Vec<&'a TreeNode> {
    let mut visible = Vec::new();
    let mut hidden_below: Option<usize> = None;

    for node in nodes {
        if let Some(depth) = hidden_below {
            if node.depth > depth {
                continue;
            }
            hidden_below = None;
        }
        visible.push(node);
        if node.is_dir && !expanded.contains(&node.path) {
            hidden_below = Some(node.depth);
        }
    }

    visible
}

/// 切换目录的展开状态。
fn toggle_expanded(expanded: &mut HashSet<String>, path: &str) {
    if !expanded.remove(path) {
        expanded.insert(path.to_owned());
    }
}

/// 画出目录树；点击目录切换当前目录，双击展开或折叠。
pub fn show_tree(
    ui: &mut egui::Ui,
    nodes: &[TreeNode],
    expanded: &mut HashSet<String>,
    current_dir: &mut String,
) {
    let p = crate::theme::palette(ui.ctx());
    let visible = visible_nodes(nodes, expanded);

    for node in visible {
        let selected = *current_dir == node.path;
        let bg = if selected {
            p.accent_soft
        } else {
            egui::Color32::TRANSPARENT
        };
        let color = if selected { p.accent } else { p.text };

        egui::Frame::default()
            .fill(bg)
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(4, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if node.depth > 0 {
                        let (_, indent) = ui.allocate_exact_size(
                            egui::vec2(node.depth as f32 * 12.0, 22.0),
                            egui::Sense::click(),
                        );
                        if indent.double_clicked() && node.is_dir {
                            toggle_expanded(expanded, &node.path);
                        }
                    }

                    if node.is_dir {
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(18.0, 22.0), egui::Sense::click());
                        let open = expanded.contains(&node.path);
                        if response.clicked() {
                            toggle_expanded(expanded, &node.path);
                            // 双击的第二下如果同时算作 clicked，这里再切换一次，
                            // 让整个双击的净效果仍是一次展开/折叠。
                            if response.double_clicked() {
                                toggle_expanded(expanded, &node.path);
                            }
                        }
                        crate::ui::icons::paint_twisty(ui.painter(), rect, open, p.text2);
                    } else {
                        ui.add_space(18.0);
                    }

                    let (icon_rect, icon_response) =
                        ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::click());
                    if node.is_dir {
                        crate::ui::icons::paint_folder(ui.painter(), icon_rect, p.text2);
                    } else {
                        crate::ui::icons::paint_file(ui.painter(), icon_rect, p.text2);
                    }
                    if icon_response.double_clicked() && node.is_dir {
                        toggle_expanded(expanded, &node.path);
                    }

                    ui.add_space(4.0);
                    let label = ui.add(
                        egui::Label::new(egui::RichText::new(&node.name).size(12.5).color(color))
                            .sense(egui::Sense::click()),
                    );
                    if label.clicked() && node.is_dir {
                        *current_dir = node.path.clone();
                    }
                    if label.double_clicked() && node.is_dir {
                        toggle_expanded(expanded, &node.path);
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zex_core::MtimeKind;

    fn entry(path: &str, is_dir: bool) -> Entry {
        Entry {
            path: zex_core::ArcPath::parse(path).unwrap(),
            size: None,
            compressed: None,
            mtime: None,
            mtime_kind: MtimeKind::Unix,
            is_dir,
            encrypted: false,
        }
    }

    #[test]
    fn builds_directory_tree_under_archive_root() {
        let entries = vec![
            entry("docs", true),
            entry("docs/a.txt", false),
            entry("docs/nested", true),
            entry("docs/nested/b.txt", false),
            entry("readme.txt", false),
        ];

        let tree = build_tree(&entries, "sample.zip");

        assert_eq!(
            tree.iter()
                .map(|node| node.name.as_str())
                .collect::<Vec<_>>(),
            vec!["sample.zip", "docs", "nested"]
        );
        assert_eq!(
            tree.iter().map(|node| node.depth).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn hides_children_of_collapsed_directories() {
        let entries = vec![
            entry("docs", true),
            entry("docs/a.txt", false),
            entry("docs/nested", true),
            entry("docs/nested/b.txt", false),
        ];
        let tree = build_tree(&entries, "sample.zip");
        let mut expanded = HashSet::new();

        assert_eq!(visible_nodes(&tree, &expanded).len(), 1);

        expanded.insert(String::new());
        assert_eq!(visible_nodes(&tree, &expanded).len(), 2);

        expanded.insert("docs".to_owned());
        assert_eq!(visible_nodes(&tree, &expanded).len(), 3);
    }
}
