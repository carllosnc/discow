use discow_core::{NodeId, NodeKind, SafetyClass, SizeTree};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative,
};
use gpui_component::StyledExt;

use crate::charts::donut::{
    DonutChartProps, compute_donut_slices, render_donut_chart, visible_scope_bytes,
};
use crate::charts::stacked_bar::render_stacked_bar_chart;
use crate::state::{ChartMode, DiscowApp, ScanState};
use crate::theme::{DiscowTheme, format_bytes};

const MAX_RANKING_ROWS: usize = 8;

impl DiscowApp {
    /// Renders the Overview tab: 2-column split with Donut/Stacked Bar chart and unboxed rankings.
    pub fn render_overview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(tree) = &self.tree else {
            return self.render_overview_empty(cx).into_any_element();
        };

        let scope_node = tree.node(self.current_node);
        let scope_name = scope_node.name.clone();
        let scope_bytes = visible_scope_bytes(tree, self.current_node);
        let can_navigate_up = scope_node.parent.is_some();
        let drive_total = self
            .volume_for_path(&tree.full_path(tree.root()))
            .map(|v| v.total_bytes)
            .filter(|&b| b > 0);

        let slices = compute_donut_slices(tree, self.current_node, 7);

        let chart_body = if slices.is_empty() {
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                .child("No visible items in this folder")
                .into_any_element()
        } else {
            match self.chart_mode {
                ChartMode::Donut => render_donut_chart(
                    slices,
                    DonutChartProps {
                        scope_name: scope_name.clone(),
                        scope_bytes,
                        drive_total_bytes: drive_total,
                        can_navigate_up,
                        hovered_slice: self.hovered_donut_slice,
                        hovered_subslice: self.hovered_donut_subslice,
                        bounds_cell: self.donut_bounds.clone(),
                    },
                    cx,
                )
                .into_any_element(),
                ChartMode::StackedBar => {
                    render_stacked_bar_chart(&slices, &scope_name, scope_bytes, cx)
                        .into_any_element()
                }
            }
        };

        let left_pane = div()
            .flex()
            .flex_col()
            .w(relative(0.46))
            .h_full()
            .p_4()
            .gap_3()
            .border_r_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child("STORAGE BREAKDOWN"),
                    )
                    .child(self.render_chart_toggle(cx)),
            )
            .child(chart_body);

        let folders = top_folders_in_scope(tree, self.current_node, MAX_RANKING_ROWS);
        let files = tree.top_files_recursive(self.current_node, MAX_RANKING_ROWS);

        let right_pane = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.render_ranking_section(
                "HEAVIEST FOLDERS",
                "folder",
                tree,
                &folders,
                scope_bytes,
                true,
                cx,
            ))
            .child(
                div()
                    .w_full()
                    .border_t_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE)),
            )
            .child(self.render_ranking_section(
                "LARGEST FILES",
                "file",
                tree,
                &files,
                scope_bytes,
                false,
                cx,
            ));

        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(left_pane)
            .child(right_pane)
            .into_any_element()
    }

    fn render_overview_empty(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let (title, detail) = match &self.scan_state {
            ScanState::Scanning(progress) => (
                "Scanning...",
                format!(
                    "{} files ({}) — {}",
                    progress.files_scanned,
                    format_bytes(progress.bytes_scanned),
                    progress.current_path.display()
                ),
            ),
            ScanState::Error(err) => ("Scan failed", err.clone()),
            ScanState::Idle => (
                "Overview",
                "Click Scan Drive or Scan Folder... to analyze disk usage.".to_string(),
            ),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(title),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(detail),
            )
    }

    fn render_chart_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .rounded(px(4.0))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .overflow_hidden()
            .child(self.render_toggle_option("Donut", ChartMode::Donut, cx))
            .child(
                div()
                    .h(px(18.0))
                    .border_l_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE)),
            )
            .child(self.render_toggle_option("Stacked Bar", ChartMode::StackedBar, cx))
    }

    fn render_toggle_option(
        &self,
        label: &'static str,
        mode: ChartMode,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.chart_mode == mode;
        let bg = if active {
            DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW)
        } else {
            DiscowTheme::color(DiscowTheme::BG_CANVAS)
        };
        let text_color = if active {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_MUTED)
        };

        div()
            .id(SharedString::from(format!("chart-toggle-{label}")))
            .px_2()
            .py(px(3.0))
            .bg(bg)
            .text_xs()
            .font_semibold()
            .text_color(text_color)
            .cursor_pointer()
            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
            .on_click(cx.listener(move |app, _ev, _win, cx| {
                app.set_chart_mode(mode, cx);
            }))
            .child(label)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_ranking_section(
        &self,
        title: &'static str,
        prefix: &'static str,
        tree: &SizeTree,
        items: &[NodeId],
        scope_bytes: u64,
        allow_drill_down: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let max_size = items
            .first()
            .map(|&id| tree.node(id).size)
            .unwrap_or(1)
            .max(1);

        let mut list = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_hidden();

        if items.is_empty() {
            list = list.child(
                div()
                    .px_4()
                    .py_3()
                    .text_xs()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .child("No items in this scope"),
            );
        } else {
            for (idx, &node_id) in items.iter().enumerate() {
                list = list.child(render_ranking_row(
                    prefix,
                    idx,
                    tree,
                    node_id,
                    max_size,
                    scope_bytes,
                    allow_drill_down,
                    cx,
                ));
            }
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .py_3()
            .child(
                div()
                    .px_4()
                    .pb_2()
                    .text_xs()
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(title),
            )
            .child(list)
    }
}

fn top_folders_in_scope(tree: &SizeTree, scope: NodeId, limit: usize) -> Vec<NodeId> {
    let mut folders: Vec<NodeId> = tree
        .node(scope)
        .children
        .iter()
        .copied()
        .filter(|&id| {
            let n = tree.node(id);
            !n.deleted
                && n.kind == NodeKind::Directory
                && n.safety != SafetyClass::ProtectedSystem
                && n.size > 0
        })
        .collect();

    folders.sort_by(|&a, &b| {
        let na = tree.node(a);
        let nb = tree.node(b);
        nb.size.cmp(&na.size).then_with(|| a.0.cmp(&b.0))
    });
    folders.truncate(limit);
    folders
}

#[allow(clippy::too_many_arguments)]
fn render_ranking_row(
    prefix: &'static str,
    idx: usize,
    tree: &SizeTree,
    node_id: NodeId,
    max_size: u64,
    scope_bytes: u64,
    allow_drill_down: bool,
    cx: &mut Context<DiscowApp>,
) -> impl IntoElement {
    let node = tree.node(node_id);
    let is_readonly = node.safety == SafetyClass::ReadOnlyApp;
    let bar_color = match node.safety {
        SafetyClass::ReadOnlyApp => DiscowTheme::COLOR_READONLY,
        SafetyClass::CleanableTarget => DiscowTheme::COLOR_CLEANABLE,
        SafetyClass::UserManageable | SafetyClass::ProtectedSystem => DiscowTheme::COLOR_USER,
    };

    let ratio = (node.size as f32 / max_size as f32).clamp(0.0, 1.0);
    let pct = if scope_bytes > 0 {
        format!("{:.1}%", (node.size as f64 / scope_bytes as f64) * 100.0)
    } else {
        "0.0%".to_string()
    };

    let group_name = SharedString::from(format!("rank-row-{prefix}-{idx}"));

    let mut name_row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w_0()
        .flex_1()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                .whitespace_nowrap()
                .overflow_x_hidden()
                .child(node.name.clone()),
        );

    if is_readonly {
        name_row = name_row.child(
            div()
                .text_xs()
                .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                .child("🔒"),
        );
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
                .id(SharedString::from(format!("open-{prefix}-{idx}")))
                .px_2()
                .py(px(2.0))
                .rounded(px(3.0))
                .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                .text_xs()
                .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                .cursor_pointer()
                .hover(|s| s.text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)))
                .on_click(cx.listener(move |app, _ev, _win, cx| {
                    cx.stop_propagation();
                    app.open_node_in_explorer(node_id, cx);
                }))
                .child("Open in Explorer"),
        );

    if !is_readonly {
        actions = actions.child(
            div()
                .id(SharedString::from(format!("del-{prefix}-{idx}")))
                .px_2()
                .py(px(2.0))
                .rounded(px(3.0))
                .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                .text_xs()
                .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                .cursor_pointer()
                .hover(|s| s.text_color(DiscowTheme::color(DiscowTheme::COLOR_DANGER)))
                .on_click(cx.listener(move |app, _ev, _win, cx| {
                    cx.stop_propagation();
                    app.request_delete(node_id, cx);
                }))
                .child("Move to Recycle Bin"),
        );
    }

    let mut row = div()
        .id(SharedString::from(format!("row-{prefix}-{idx}")))
        .group(group_name)
        .flex()
        .flex_col()
        .gap_1()
        .px_4()
        .py_2()
        .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)));

    if allow_drill_down && node.kind == NodeKind::Directory {
        row = row
            .cursor_pointer()
            .on_click(cx.listener(move |app, _ev, _win, cx| {
                app.navigate_to(node_id, cx);
            }));
    }

    row.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(name_row)
            .child(actions)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                            .child(format_bytes(node.size)),
                    )
                    .child(
                        div()
                            .w(px(40.0))
                            .text_right()
                            .text_xs()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                            .child(pct),
                    ),
            ),
    )
    .child(
        div()
            .w_full()
            .h(px(3.0))
            .rounded(px(1.5))
            .overflow_hidden()
            .bg(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
                div()
                    .h_full()
                    .w(relative(ratio))
                    .bg(DiscowTheme::color(bar_color)),
            ),
    )
}
