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

/// 按归档顺序构建扁平节点列表；缺失的父目录会补出来。
pub fn build_tree(entries: &[Entry]) -> Vec<TreeNode> {
    let mut nodes = Vec::new();
    let mut seen_dirs = HashSet::new();

    for entry in entries {
        let path = entry.path.as_str();
        let parts: Vec<&str> = path.split('/').collect();
        for (index, part) in parts.iter().enumerate() {
            let is_last = index + 1 == parts.len();
            let node_path = parts[..=index].join("/");
            if is_last && !entry.is_dir {
                nodes.push(TreeNode {
                    name: (*part).to_owned(),
                    path: node_path,
                    depth: index,
                    is_dir: false,
                });
            } else if seen_dirs.insert(node_path.clone()) {
                nodes.push(TreeNode {
                    name: (*part).to_owned(),
                    path: node_path,
                    depth: index,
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

/// 画出目录树；点击目录切换当前目录。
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
                    ui.add_space(node.depth as f32 * 12.0);

                    if node.is_dir {
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(18.0, 22.0), egui::Sense::click());
                        let open = expanded.contains(&node.path);
                        if response.clicked() {
                            if open {
                                expanded.remove(&node.path);
                            } else {
                                expanded.insert(node.path.clone());
                            }
                        }
                        crate::ui::icons::paint_twisty(ui.painter(), rect, open, p.text2);
                    } else {
                        ui.add_space(18.0);
                    }

                    let (icon_rect, _) =
                        ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
                    if node.is_dir {
                        crate::ui::icons::paint_folder(ui.painter(), icon_rect, p.text2);
                    } else {
                        crate::ui::icons::paint_file(ui.painter(), icon_rect, p.text2);
                    }

                    ui.add_space(4.0);
                    let label = ui.selectable_label(
                        false,
                        egui::RichText::new(&node.name).size(12.5).color(color),
                    );
                    if label.clicked() && node.is_dir {
                        *current_dir = node.path.clone();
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
    fn builds_nested_tree_in_archive_order() {
        let entries = vec![
            entry("docs", true),
            entry("docs/a.txt", false),
            entry("readme.txt", false),
        ];

        let tree = build_tree(&entries);

        assert_eq!(
            tree.iter().map(|node| node.depth).collect::<Vec<_>>(),
            vec![0, 1, 0]
        );
        assert_eq!(tree[1].name, "a.txt");
        assert_eq!(tree[1].path, "docs/a.txt");
    }

    #[test]
    fn hides_children_of_collapsed_directories() {
        let entries = vec![
            entry("docs", true),
            entry("docs/a.txt", false),
            entry("readme.txt", false),
        ];
        let tree = build_tree(&entries);
        let mut expanded = HashSet::new();

        let visible = visible_nodes(&tree, &expanded);
        assert_eq!(visible.len(), 2);

        expanded.insert("docs".to_owned());
        let visible = visible_nodes(&tree, &expanded);
        assert_eq!(visible.len(), 3);
    }
}
