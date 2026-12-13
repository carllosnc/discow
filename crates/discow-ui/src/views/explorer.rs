use std::collections::HashSet;

use discow_core::{NodeId, NodeKind, SafetyClass, SizeTree};
use gpui::{
    AnimationExt, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    SpringAnimation, SpringConfig, StatefulInteractiveElement, Styled, Transformation, div,
    percentage, px, relative, uniform_list,
};
use gpui_component::StyledExt;

use crate::charts::donut::visible_scope_bytes;
use crate::icons::{PhosphorIcon, icon};
use crate::state::DiscowApp;
use crate::theme::{DiscowTheme, format_bytes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExplorerRow {
    pub node_id: NodeId,
    pub depth: usize,
    pub has_children: bool,
    pub is_expanded: bool,
}

impl DiscowApp {
    /// Renders the Explorer tab: virtualized hierarchical tree list synced with `current_node`.
    pub fn render_explorer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(tree) = &self.tree else {
            return self.render_explorer_empty(cx).into_any_element();
        };

        let scope_bytes = visible_scope_bytes(tree, self.current_node).max(1);
        let rows = flatten_explorer_rows(tree, self.current_node, &self.explorer_expanded);
        let row_count = rows.len();
        let has_expanded = !self.explorer_expanded.is_empty();

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_size(DiscowTheme::text_xs())
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child("NAME"),
                    )
                    .child(render_collapse_all_button(
                        has_expanded,
                        cx.listener(|app, _ev, _win, cx| {
                            app.collapse_all_explorer(cx);
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(88.0))
                            .text_size(DiscowTheme::text_xs())
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child("SHARE"),
                    )
                    .child(
                        div()
                            .w(px(84.0))
                            .text_right()
                            .text_size(DiscowTheme::text_xs())
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child("SIZE"),
                    )
                    .child(
                        div()
                            .w(px(50.0))
                            .text_right()
                            .text_size(DiscowTheme::text_xs())
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child("%"),
                    )
                    .child(
                        div()
                            .w(px(68.0))
                            .text_right()
                            .text_size(DiscowTheme::text_xs())
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child("FILES"),
                    ),
            );

        if rows.is_empty() {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .rounded(px(DiscowTheme::SECTION_RADIUS))
                .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
                .overflow_hidden()
                .child(header)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .text_size(DiscowTheme::text_md())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                        .child("No visible items in this folder"),
                )
                .into_any_element();
        }

        let list = uniform_list(
            "explorer-tree-list",
            row_count,
            cx.processor(move |app, range: std::ops::Range<usize>, _window, cx| {
                let Some(tree) = &app.tree else {
                    return Vec::new();
                };
                let can_delete = !app.is_deleting && !app.has_active_scans();
                let mut rendered = Vec::with_capacity(range.len());
                for idx in range {
                    let Some(&row) = rows.get(idx) else {
                        continue;
                    };
                    rendered.push(render_explorer_row(
                        idx,
                        row,
                        tree,
                        scope_bytes,
                        can_delete,
                        cx,
                    ));
                }
                rendered
            }),
        )
        .track_scroll(&self.explorer_scroll_handle)
        .flex_1()
        .w_full();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .overflow_hidden()
            .child(header)
            .child(list)
            .into_any_element()
    }

    fn render_explorer_empty(&self, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_empty_scan_state(
            PhosphorIcon::TreeStructure,
            "Explorer",
            "Browse folders and files by size.",
            cx,
        )
    }
}

fn render_explorer_row(
    idx: usize,
    row: ExplorerRow,
    tree: &SizeTree,
    scope_bytes: u64,
    can_delete: bool,
    cx: &mut Context<DiscowApp>,
) -> impl IntoElement + use<> {
    let node_id = row.node_id;
    let node = tree.node(node_id);
    let is_readonly = node.safety == SafetyClass::ReadOnlyApp;
    let is_dir = node.kind == NodeKind::Directory;
    let bar_color = match node.safety {
        SafetyClass::ReadOnlyApp => DiscowTheme::COLOR_READONLY,
        SafetyClass::CleanableTarget => DiscowTheme::COLOR_CLEANABLE,
        SafetyClass::UserManageable | SafetyClass::ProtectedSystem => DiscowTheme::COLOR_USER,
    };

    let ratio = (node.size as f32 / scope_bytes as f32).clamp(0.0, 1.0);
    let pct = format!("{:.1}%", (node.size as f64 / scope_bytes as f64) * 100.0);
    let group_name = SharedString::from(format!("explorer-row-grp-{idx}"));
    let indent = 16.0 + (row.depth as f32) * 18.0;

    let chevron = if row.has_children {
        let target_turn = if row.is_expanded { 0.25_f32 } else { 0.0_f32 };
        div()
            .id(SharedString::from(format!("explorer-chevron-{idx}")))
            .flex()
            .items_center()
            .justify_center()
            .w(px(16.0))
            .h(px(16.0))
            .rounded(px(3.0))
            .cursor_pointer()
            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW)))
            .active(|s| s.opacity(0.75))
            .on_click(cx.listener(move |app, _ev, _win, cx| {
                cx.stop_propagation();
                app.toggle_explorer_expanded(node_id, cx);
            }))
            .child(
                icon(
                    PhosphorIcon::CaretRight,
                    12.0,
                    DiscowTheme::color(DiscowTheme::TEXT_MUTED),
                )
                .with_spring(
                    ("explorer-chevron-spring", node_id.0 as usize),
                    SpringAnimation::new(SpringConfig::new(420.0, 41.0, 1.0)).to(target_turn),
                    |svg_el, turn| {
                        svg_el.with_transformation(Transformation::rotate(percentage(
                            turn.clamp(0.0, 1.0),
                        )))
                    },
                ),
            )
            .into_any_element()
    } else {
        div().w(px(16.0)).into_any_element()
    };

    let kind_icon = match node.kind {
        NodeKind::Directory => PhosphorIcon::Folder,
        NodeKind::File => PhosphorIcon::File,
        NodeKind::ReparsePoint => PhosphorIcon::Link,
    };
    let kind_color = match node.kind {
        NodeKind::Directory => DiscowTheme::color(bar_color),
        NodeKind::File => DiscowTheme::color(DiscowTheme::TEXT_MUTED),
        NodeKind::ReparsePoint => DiscowTheme::color(DiscowTheme::TEXT_DIM),
    };

    let mut left = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w_0()
        .flex_1()
        .child(chevron)
        .child(icon(kind_icon, 15.0, kind_color))
        .child(
            div()
                .text_size(DiscowTheme::text_sm())
                .font_medium()
                .text_color(if is_readonly {
                    DiscowTheme::color(DiscowTheme::TEXT_MUTED)
                } else {
                    DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
                })
                .min_w_0()
                .whitespace_nowrap()
                .overflow_x_hidden()
                .child(node.name.clone()),
        );

    if is_readonly {
        left = left.child(icon(
            PhosphorIcon::LockSimple,
            13.0,
            DiscowTheme::color(DiscowTheme::TEXT_DIM),
        ));
    }

    let mut actions = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .opacity(0.0)
        .group_hover(group_name.clone(), |s| s.opacity(1.0))
        .child(
            div()
                .id(SharedString::from(format!("explorer-open-{idx}")))
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .px_3()
                .py(px(3.0))
                .rounded(px(999.0))
                .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                .text_size(DiscowTheme::text_xs())
                .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                .cursor_pointer()
                .hover(|s| s.text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)))
                .on_click(cx.listener(move |app, _ev, _win, cx| {
                    cx.stop_propagation();
                    app.open_node_in_explorer(node_id, cx);
                }))
                .child(icon(
                    PhosphorIcon::ArrowSquareOut,
                    12.0,
                    DiscowTheme::color(DiscowTheme::TEXT_MUTED),
                ))
                .child("Open in Explorer"),
        );

    if !is_readonly {
        let trash_color = if can_delete {
            DiscowTheme::color(DiscowTheme::TEXT_MUTED)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_DIM)
        };
        let mut trash_btn = div()
            .id(SharedString::from(format!("explorer-trash-{idx}")))
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_3()
            .py(px(3.0))
            .rounded(px(999.0))
            .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
            .text_size(DiscowTheme::text_xs())
            .text_color(trash_color)
            .child(icon(PhosphorIcon::Trash, 12.0, trash_color))
            .child("Trash");
        if can_delete {
            trash_btn = trash_btn
                .cursor_pointer()
                .hover(|s| s.text_color(DiscowTheme::color(DiscowTheme::COLOR_DANGER)))
                .on_click(cx.listener(move |app, _ev, _win, cx| {
                    cx.stop_propagation();
                    app.request_delete(node_id, cx);
                }));
        }
        actions = actions.child(trash_btn);
    }

    let mut row_el = div()
        .id(SharedString::from(format!("explorer-row-{idx}")))
        .group(group_name)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(36.0))
        .pl(px(indent))
        .pr_4()
        .gap_3()
        .border_b_1()
        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
        .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)));

    if is_dir && row.has_children {
        row_el = row_el
            .cursor_pointer()
            .on_click(cx.listener(move |app, _ev, _win, cx| {
                app.toggle_explorer_expanded(node_id, cx);
            }));
    }

    row_el.child(left).child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .flex_shrink_0()
            .child(actions)
            .child(
                div()
                    .w(px(88.0))
                    .h(px(4.0))
                    .rounded(px(2.0))
                    .overflow_hidden()
                    .bg(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .child(
                        div()
                            .h_full()
                            .w(relative(ratio))
                            .bg(DiscowTheme::color(bar_color)),
                    ),
            )
            .child(
                div()
                    .w(px(88.0))
                    .text_right()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_sm())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(format_bytes(node.size)),
            )
            .child(
                div()
                    .w(px(54.0))
                    .text_right()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .child(pct),
            )
            .child(
                div()
                    .w(px(72.0))
                    .text_right()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .child(format!("{}", node.file_count)),
            ),
    )
}

fn render_collapse_all_button(
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let text_color = if enabled {
        DiscowTheme::color(DiscowTheme::TEXT_MUTED)
    } else {
        DiscowTheme::color(DiscowTheme::TEXT_DIM)
    };

    let mut btn = div()
        .id("explorer-collapse-all")
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .px_3()
        .py(px(3.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
        .text_size(DiscowTheme::text_xs())
        .text_color(text_color)
        .child(icon(PhosphorIcon::ArrowsInLineVertical, 12.0, text_color))
        .child("Collapse All");

    if enabled {
        btn = btn
            .cursor_pointer()
            .hover(|s| {
                s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
            })
            .active(|s| s.opacity(0.75))
            .on_click(on_click);
    }

    btn
}

pub(crate) fn flatten_explorer_rows(
    tree: &SizeTree,
    scope: NodeId,
    expanded: &HashSet<NodeId>,
) -> Vec<ExplorerRow> {
    let mut out = Vec::new();
    append_children(tree, scope, 0, expanded, &mut out);
    out
}

fn append_children(
    tree: &SizeTree,
    parent: NodeId,
    depth: usize,
    expanded: &HashSet<NodeId>,
    out: &mut Vec<ExplorerRow>,
) {
    let mut children: Vec<NodeId> = tree
        .node(parent)
        .children
        .iter()
        .copied()
        .filter(|&id| {
            let n = tree.node(id);
            !n.deleted && n.safety != SafetyClass::ProtectedSystem
        })
        .collect();

    children.sort_by(|&a, &b| {
        let na = tree.node(a);
        let nb = tree.node(b);
        nb.size.cmp(&na.size).then_with(|| a.0.cmp(&b.0))
    });

    for child_id in children {
        let child = tree.node(child_id);
        let has_children = child.kind == NodeKind::Directory
            && child.children.iter().any(|&gc| {
                let gcn = tree.node(gc);
                !gcn.deleted && gcn.safety != SafetyClass::ProtectedSystem
            });
        let is_expanded = has_children && expanded.contains(&child_id);

        out.push(ExplorerRow {
            node_id: child_id,
            depth,
            has_children,
            is_expanded,
        });

        if is_expanded {
            append_children(tree, child_id, depth + 1, expanded, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;

    use discow_core::{NodeKind, SafetyClass, SizeTree};

    use super::flatten_explorer_rows;

    #[test]
    fn test_flatten_explorer_rows_respects_safety_deleted_and_expansion() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();

        let windows = tree.add_child(
            root,
            "Windows".to_string(),
            NodeKind::Directory,
            SafetyClass::ProtectedSystem,
            0,
        );
        tree.add_child(
            windows,
            "System32".to_string(),
            NodeKind::Directory,
            SafetyClass::ProtectedSystem,
            0,
        );

        let prog = tree.add_child(
            root,
            "Program Files".to_string(),
            NodeKind::Directory,
            SafetyClass::ReadOnlyApp,
            0,
        );
        tree.add_child(
            prog,
            "app.exe".to_string(),
            NodeKind::File,
            SafetyClass::ReadOnlyApp,
            300,
        );

        let users = tree.add_child(
            root,
            "Users".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        let docs = tree.add_child(
            users,
            "Documents".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        tree.add_child(
            docs,
            "video.mp4".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            500,
        );
        let deleted_file = tree.add_child(
            users,
            "old.zip".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            200,
        );
        tree.finalize_aggregates();
        let _ = tree.mark_deleted(deleted_file);

        let mut expanded = HashSet::new();
        let collapsed = flatten_explorer_rows(&tree, root, &expanded);
        assert_eq!(collapsed.len(), 2);
        assert_eq!(collapsed[0].node_id, users);
        assert_eq!(collapsed[0].depth, 0);
        assert!(collapsed[0].has_children);
        assert!(!collapsed[0].is_expanded);
        assert_eq!(collapsed[1].node_id, prog);

        expanded.insert(users);
        let with_users = flatten_explorer_rows(&tree, root, &expanded);
        assert_eq!(with_users.len(), 3);
        assert_eq!(with_users[0].node_id, users);
        assert!(with_users[0].is_expanded);
        assert_eq!(with_users[1].node_id, docs);
        assert_eq!(with_users[1].depth, 1);
        assert_eq!(with_users[2].node_id, prog);
    }
}
