use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use discow_core::{NodeId, NodeKind, SafetyClass, SizeTree};
use gpui::{
    Bounds, Context, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, PathBuilder, Pixels, StatefulInteractiveElement, Styled, canvas,
    div, point, px, rgba,
};
use gpui_component::StyledExt;

use crate::icons::{PhosphorIcon, icon};
use crate::state::DiscowApp;
use crate::theme::{DiscowTheme, format_bytes};

const SLICE_PALETTE: &[u32] = &[
    DiscowTheme::COLOR_USER,
    DiscowTheme::COLOR_CYAN,
    DiscowTheme::COLOR_FREE,
    0x8B5CF6,
    0xEC4899,
    0x6366F1,
    0x14B8A6,
    0xF97316,
];
const OTHER_SLICE_COLOR: u32 = 0x404040;

#[derive(Debug, Clone)]
pub struct DonutSubSlice {
    pub node_id: Option<NodeId>,
    pub label: String,
    pub bytes: u64,
    pub fraction: f32,
    pub start_angle: f32,
    pub end_angle: f32,
    pub color: u32,
    pub is_readonly: bool,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct DonutSlice {
    pub node_id: Option<NodeId>,
    pub label: String,
    pub bytes: u64,
    pub fraction: f32,
    pub start_angle: f32,
    pub end_angle: f32,
    pub color: u32,
    pub is_readonly: bool,
    pub is_dir: bool,
    pub children: Vec<DonutSubSlice>,
}

fn slice_color(safety: SafetyClass, palette_idx: usize) -> u32 {
    match safety {
        SafetyClass::ReadOnlyApp => DiscowTheme::COLOR_READONLY,
        SafetyClass::CleanableTarget => DiscowTheme::COLOR_CLEANABLE,
        SafetyClass::UserManageable | SafetyClass::ProtectedSystem => {
            SLICE_PALETTE[palette_idx % SLICE_PALETTE.len()]
        }
    }
}

fn visible_sorted_children(tree: &SizeTree, parent: NodeId) -> Vec<NodeId> {
    let mut children: Vec<NodeId> = tree
        .node(parent)
        .children
        .iter()
        .copied()
        .filter(|&id| {
            let n = tree.node(id);
            !n.deleted && n.safety != SafetyClass::ProtectedSystem && n.size > 0
        })
        .collect();

    children.sort_by(|&a, &b| {
        let na = tree.node(a);
        let nb = tree.node(b);
        nb.size.cmp(&na.size).then_with(|| a.0.cmp(&b.0))
    });
    children
}

/// Returns the total byte size of visible (non-deleted, non-`ProtectedSystem`) children of `scope`.
pub fn visible_scope_bytes(tree: &SizeTree, scope: NodeId) -> u64 {
    tree.node(scope)
        .children
        .iter()
        .copied()
        .map(|id| tree.node(id))
        .filter(|n| !n.deleted && n.safety != SafetyClass::ProtectedSystem)
        .map(|n| n.size)
        .sum()
}

fn compute_sub_slices(
    tree: &SizeTree,
    parent: NodeId,
    start_angle: f32,
    end_angle: f32,
    max_sub_slices: usize,
) -> Vec<DonutSubSlice> {
    let children = visible_sorted_children(tree, parent);
    if children.is_empty() {
        return Vec::new();
    }

    let total_bytes: u64 = children.iter().map(|&id| tree.node(id).size).sum();
    if total_bytes == 0 {
        return Vec::new();
    }

    let span = end_angle - start_angle;
    let take_count = if children.len() > max_sub_slices {
        max_sub_slices
    } else {
        children.len()
    };

    let mut result = Vec::with_capacity(take_count + 1);
    let mut cursor = start_angle;

    for (idx, &child_id) in children.iter().take(take_count).enumerate() {
        let node = tree.node(child_id);
        let fraction = node.size as f32 / total_bytes as f32;
        let next = if idx + 1 == take_count && children.len() <= max_sub_slices {
            end_angle
        } else {
            cursor + span * fraction
        };

        result.push(DonutSubSlice {
            node_id: Some(child_id),
            label: node.name.clone(),
            bytes: node.size,
            fraction,
            start_angle: cursor,
            end_angle: next,
            color: slice_color(node.safety, idx + 2),
            is_readonly: node.safety == SafetyClass::ReadOnlyApp,
            is_dir: node.kind == NodeKind::Directory,
        });
        cursor = next;
    }

    if children.len() > max_sub_slices {
        let other_bytes: u64 = children[take_count..]
            .iter()
            .map(|&id| tree.node(id).size)
            .sum();
        if other_bytes > 0 {
            result.push(DonutSubSlice {
                node_id: None,
                label: "Other".to_string(),
                bytes: other_bytes,
                fraction: other_bytes as f32 / total_bytes as f32,
                start_angle: cursor,
                end_angle,
                color: OTHER_SLICE_COLOR,
                is_readonly: false,
                is_dir: false,
            });
        }
    }

    result
}

pub fn compute_donut_slices(tree: &SizeTree, scope: NodeId, max_slices: usize) -> Vec<DonutSlice> {
    if max_slices == 0 {
        return Vec::new();
    }

    let children = visible_sorted_children(tree, scope);
    if children.is_empty() {
        return Vec::new();
    }

    let total_bytes: u64 = children.iter().map(|&id| tree.node(id).size).sum();
    if total_bytes == 0 {
        return Vec::new();
    }

    let has_other = children.len() > max_slices;
    let take_count = if has_other {
        max_slices
    } else {
        children.len()
    };
    let start_origin = -FRAC_PI_2;
    let end_origin = start_origin + TAU;

    let mut slices = Vec::with_capacity(take_count + usize::from(has_other));
    let mut cursor = start_origin;

    for (idx, &child_id) in children.iter().take(take_count).enumerate() {
        let node = tree.node(child_id);
        let fraction = node.size as f32 / total_bytes as f32;
        let next = if !has_other && idx + 1 == take_count {
            end_origin
        } else {
            cursor + TAU * fraction
        };

        let sub_slices = if node.kind == NodeKind::Directory {
            compute_sub_slices(tree, child_id, cursor, next, 5)
        } else {
            Vec::new()
        };

        slices.push(DonutSlice {
            node_id: Some(child_id),
            label: node.name.clone(),
            bytes: node.size,
            fraction,
            start_angle: cursor,
            end_angle: next,
            color: slice_color(node.safety, idx),
            is_readonly: node.safety == SafetyClass::ReadOnlyApp,
            is_dir: node.kind == NodeKind::Directory,
            children: sub_slices,
        });
        cursor = next;
    }

    if has_other {
        let other_bytes: u64 = children[take_count..]
            .iter()
            .map(|&id| tree.node(id).size)
            .sum();
        slices.push(DonutSlice {
            node_id: None,
            label: "Other".to_string(),
            bytes: other_bytes,
            fraction: other_bytes as f32 / total_bytes as f32,
            start_angle: cursor,
            end_angle: end_origin,
            color: OTHER_SLICE_COLOR,
            is_readonly: false,
            is_dir: false,
            children: Vec::new(),
        });
    }

    slices
}

#[derive(Clone, Copy)]
struct DonutGeometry {
    cx: f32,
    cy: f32,
    r1_inner: f32,
    r1_outer: f32,
    r2_inner: f32,
    r2_outer: f32,
}

impl DonutGeometry {
    fn from_bounds(bounds: Bounds<Pixels>) -> Option<Self> {
        let w = f32::from(bounds.size.width);
        let h = f32::from(bounds.size.height);
        let radius = (w.min(h) * 0.5 - 8.0).max(0.0);
        if radius < 36.0 {
            return None;
        }
        Some(Self {
            cx: f32::from(bounds.origin.x) + w * 0.5,
            cy: f32::from(bounds.origin.y) + h * 0.5,
            r1_inner: radius * 0.44,
            r1_outer: radius * 0.74,
            r2_inner: radius * 0.78,
            r2_outer: radius * 0.96,
        })
    }
}

enum DonutHit {
    Center,
    Ring1(usize),
    Ring2(usize, usize),
    Outside,
}

fn normalize_angle_from_top(dx: f32, dy: f32) -> f32 {
    let mut angle = dy.atan2(dx);
    if angle < -FRAC_PI_2 {
        angle += TAU;
    }
    angle
}

fn hit_test_donut(
    bounds: Bounds<Pixels>,
    pos: gpui::Point<Pixels>,
    slices: &[DonutSlice],
) -> DonutHit {
    let Some(geom) = DonutGeometry::from_bounds(bounds) else {
        return DonutHit::Outside;
    };

    let dx = f32::from(pos.x) - geom.cx;
    let dy = f32::from(pos.y) - geom.cy;
    let dist = (dx * dx + dy * dy).sqrt();

    if dist < geom.r1_inner {
        return DonutHit::Center;
    }

    let angle = normalize_angle_from_top(dx, dy);

    if dist >= geom.r1_inner && dist <= geom.r1_outer + 3.0 {
        for (idx, slice) in slices.iter().enumerate() {
            if angle >= slice.start_angle && angle <= slice.end_angle {
                return DonutHit::Ring1(idx);
            }
        }
    } else if dist >= geom.r2_inner && dist <= geom.r2_outer + 3.0 {
        for (idx, slice) in slices.iter().enumerate() {
            for (sub_idx, sub) in slice.children.iter().enumerate() {
                if angle >= sub.start_angle && angle <= sub.end_angle {
                    return DonutHit::Ring2(idx, sub_idx);
                }
            }
        }
    }

    DonutHit::Outside
}

fn append_arc(
    builder: &mut PathBuilder,
    cx: f32,
    cy: f32,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    sweep: bool,
) {
    let span = (end_angle - start_angle).abs();
    if span > PI {
        let mid = (start_angle + end_angle) * 0.5;
        let mid_pt = point(px(cx + radius * mid.cos()), px(cy + radius * mid.sin()));
        let end_pt = point(
            px(cx + radius * end_angle.cos()),
            px(cy + radius * end_angle.sin()),
        );
        builder.arc_to(point(px(radius), px(radius)), px(0.0), false, sweep, mid_pt);
        builder.arc_to(point(px(radius), px(radius)), px(0.0), false, sweep, end_pt);
    } else {
        let end_pt = point(
            px(cx + radius * end_angle.cos()),
            px(cy + radius * end_angle.sin()),
        );
        builder.arc_to(point(px(radius), px(radius)), px(0.0), false, sweep, end_pt);
    }
}

fn build_annular_sector_path(
    cx: f32,
    cy: f32,
    r_inner: f32,
    r_outer: f32,
    start_angle: f32,
    end_angle: f32,
) -> Option<gpui::Path> {
    let raw_span = end_angle - start_angle;
    if raw_span <= 0.002 {
        return None;
    }

    let gap = if raw_span > 0.04 { 0.008 } else { 0.0 };
    let a0 = start_angle + gap * 0.5;
    let a1 = end_angle - gap * 0.5;
    if a1 <= a0 {
        return None;
    }

    let mut builder = PathBuilder::fill();
    let p_outer_start = point(px(cx + r_outer * a0.cos()), px(cy + r_outer * a0.sin()));
    let p_inner_end = point(px(cx + r_inner * a1.cos()), px(cy + r_inner * a1.sin()));

    builder.move_to(p_outer_start);
    append_arc(&mut builder, cx, cy, r_outer, a0, a1, true);
    builder.line_to(p_inner_end);
    append_arc(&mut builder, cx, cy, r_inner, a1, a0, false);
    builder.close();
    builder.build().ok()
}

fn with_alpha(hex: u32, alpha: u8) -> Hsla {
    rgba((hex << 8) | u32::from(alpha)).into()
}

pub struct DonutChartProps {
    pub scope_name: String,
    pub scope_bytes: u64,
    pub drive_total_bytes: Option<u64>,
    pub can_navigate_up: bool,
    pub hovered_slice: Option<usize>,
    pub hovered_subslice: Option<(usize, usize)>,
    pub bounds_cell: Rc<Cell<Option<Bounds<Pixels>>>>,
}

pub fn render_donut_chart(
    slices: Vec<DonutSlice>,
    props: DonutChartProps,
    cx: &mut Context<DiscowApp>,
) -> impl IntoElement {
    let DonutChartProps {
        scope_name,
        scope_bytes,
        drive_total_bytes,
        can_navigate_up,
        hovered_slice,
        hovered_subslice,
        bounds_cell,
    } = props;

    let (center_title, center_readonly, center_size, center_sub, center_hint) =
        if let Some((idx, sub_idx)) = hovered_subslice
            && let Some(sub) = slices.get(idx).and_then(|s| s.children.get(sub_idx))
        {
            let pct = if scope_bytes > 0 {
                (sub.bytes as f64 / scope_bytes as f64) * 100.0
            } else {
                0.0
            };
            (
                sub.label.clone(),
                sub.is_readonly,
                format_bytes(sub.bytes),
                format!("{pct:.1}% · {:.1}% of parent", sub.fraction * 100.0),
                None,
            )
        } else if let Some(idx) = hovered_slice
            && let Some(slice) = slices.get(idx)
        {
            (
                slice.label.clone(),
                slice.is_readonly,
                format_bytes(slice.bytes),
                format!("{:.1}% of scope", slice.fraction * 100.0),
                None,
            )
        } else {
            let sub = drive_total_bytes
                .filter(|&total| total > 0)
                .map(|total| {
                    let pct = (scope_bytes as f64 / total as f64) * 100.0;
                    format!("{pct:.1}% of drive")
                })
                .unwrap_or_else(|| "Current scope".to_string());
            let hint = can_navigate_up.then_some("Click center ↑");
            (scope_name, false, format_bytes(scope_bytes), sub, hint)
        };

    let slices_for_paint = slices.clone();
    let slices_for_move = slices.clone();
    let slices_for_click = slices;
    let bounds_for_prepaint = bounds_cell.clone();
    let bounds_for_move = bounds_cell.clone();
    let bounds_for_click = bounds_cell;

    div()
        .id("donut-chart-area")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .flex_1()
        .min_h(px(280.0))
        .on_hover(cx.listener(|app, hovered: &bool, _win, cx| {
            if !*hovered {
                app.set_hovered_donut(None, None, cx);
            }
        }))
        .on_mouse_move(cx.listener(move |app, ev: &MouseMoveEvent, _win, cx| {
            let Some(bounds) = bounds_for_move.get() else {
                return;
            };
            match hit_test_donut(bounds, ev.position, &slices_for_move) {
                DonutHit::Ring1(idx) => app.set_hovered_donut(Some(idx), None, cx),
                DonutHit::Ring2(idx, sub_idx) => {
                    app.set_hovered_donut(Some(idx), Some((idx, sub_idx)), cx)
                }
                DonutHit::Center | DonutHit::Outside => app.set_hovered_donut(None, None, cx),
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |app, ev: &MouseDownEvent, _win, cx| {
                let Some(bounds) = bounds_for_click.get() else {
                    return;
                };
                match hit_test_donut(bounds, ev.position, &slices_for_click) {
                    DonutHit::Center => app.navigate_up(cx),
                    DonutHit::Ring1(idx) => {
                        if let Some(slice) = slices_for_click.get(idx)
                            && slice.is_dir
                            && let Some(id) = slice.node_id
                        {
                            app.navigate_to(id, cx);
                        }
                    }
                    DonutHit::Ring2(idx, sub_idx) => {
                        if let Some(sub) = slices_for_click
                            .get(idx)
                            .and_then(|s| s.children.get(sub_idx))
                            && sub.is_dir
                            && let Some(id) = sub.node_id
                        {
                            app.navigate_to(id, cx);
                        }
                    }
                    DonutHit::Outside => {}
                }
            }),
        )
        .child(
            canvas(
                move |bounds, _win, _cx| {
                    bounds_for_prepaint.set(Some(bounds));
                },
                move |bounds, _, window, _cx| {
                    let Some(geom) = DonutGeometry::from_bounds(bounds) else {
                        return;
                    };

                    for (idx, slice) in slices_for_paint.iter().enumerate() {
                        let is_ring1_hovered =
                            hovered_slice == Some(idx) && hovered_subslice.is_none();
                        let r_outer = if is_ring1_hovered {
                            geom.r1_outer + 3.0
                        } else {
                            geom.r1_outer
                        };
                        let alpha = if hovered_slice.is_none() || hovered_slice == Some(idx) {
                            0xFF
                        } else {
                            0x99
                        };

                        if let Some(path) = build_annular_sector_path(
                            geom.cx,
                            geom.cy,
                            geom.r1_inner,
                            r_outer,
                            slice.start_angle,
                            slice.end_angle,
                        ) {
                            window.paint_path(path, with_alpha(slice.color, alpha));
                        }

                        for (sub_idx, sub) in slice.children.iter().enumerate() {
                            let is_sub_hovered = hovered_subslice == Some((idx, sub_idx));
                            let sub_outer = if is_sub_hovered {
                                geom.r2_outer + 3.0
                            } else {
                                geom.r2_outer
                            };
                            let sub_alpha = if is_sub_hovered {
                                0xFF
                            } else if hovered_slice == Some(idx) {
                                0xCC
                            } else {
                                0x80
                            };

                            if let Some(path) = build_annular_sector_path(
                                geom.cx,
                                geom.cy,
                                geom.r2_inner,
                                sub_outer,
                                sub.start_angle,
                                sub.end_angle,
                            ) {
                                window.paint_path(path, with_alpha(sub.color, sub_alpha));
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .child({
            let mut title_row = div()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_1()
                .max_w(px(152.0));

            if center_readonly {
                title_row = title_row.child(icon(
                    PhosphorIcon::LockSimple,
                    13.0,
                    DiscowTheme::color(DiscowTheme::TEXT_DIM),
                ));
            }

            title_row = title_row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_center()
                    .text_size(DiscowTheme::text_sm())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(center_title),
            );

            let mut center_col = div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .child(title_row)
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_center()
                        .font_family(DiscowTheme::FONT_MONO)
                        .text_size(DiscowTheme::text_xl())
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .child(center_size),
                )
                .child(
                    div()
                        .max_w(px(156.0))
                        .truncate()
                        .text_center()
                        .font_family(DiscowTheme::FONT_MONO)
                        .text_size(DiscowTheme::text_xs())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                        .child(center_sub),
                );

            if let Some(hint) = center_hint {
                center_col = center_col.child(
                    div()
                        .max_w(px(140.0))
                        .truncate()
                        .text_center()
                        .text_size(px(11.0))
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                        .child(hint),
                );
            }

            center_col
        })
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;
    use std::path::PathBuf;

    use discow_core::{NodeKind, SafetyClass, SizeTree};

    use super::*;

    #[test]
    fn test_compute_donut_slices_caps_and_aggregates_other() {
        let mut tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let root = tree.root();

        for i in 0..10 {
            let dir = tree.add_child(
                root,
                format!("folder_{i}"),
                NodeKind::Directory,
                SafetyClass::UserManageable,
                0,
            );
            tree.add_child(
                dir,
                "data.bin".to_string(),
                NodeKind::File,
                SafetyClass::UserManageable,
                (10 - i as u64) * 1000,
            );
        }
        tree.finalize_aggregates();

        let slices = compute_donut_slices(&tree, root, 6);
        assert_eq!(slices.len(), 7);
        assert!(slices[..6].iter().all(|s| s.node_id.is_some()));

        let other = &slices[6];
        assert_eq!(other.label, "Other");
        assert_eq!(other.node_id, None);
        assert_eq!(other.bytes, 4000 + 3000 + 2000 + 1000);

        let total_angle: f32 = slices.iter().map(|s| s.end_angle - s.start_angle).sum();
        assert!(
            (total_angle - TAU).abs() < 1e-4,
            "total_angle={total_angle}"
        );
    }

    #[test]
    fn test_compute_donut_slices_empty_scope() {
        let tree = SizeTree::new("C:\\".to_string(), PathBuf::from("C:\\"));
        let slices = compute_donut_slices(&tree, tree.root(), 6);
        assert!(slices.is_empty());
    }

    #[test]
    fn test_visible_scope_bytes_excludes_protected_system() {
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
            "ntoskrnl.exe".to_string(),
            NodeKind::File,
            SafetyClass::ProtectedSystem,
            5_000,
        );

        let users = tree.add_child(
            root,
            "Users".to_string(),
            NodeKind::Directory,
            SafetyClass::UserManageable,
            0,
        );
        tree.add_child(
            users,
            "data.bin".to_string(),
            NodeKind::File,
            SafetyClass::UserManageable,
            3_000,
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
            2_000,
        );

        tree.finalize_aggregates();

        assert_eq!(visible_scope_bytes(&tree, root), 5_000);
        let slices = compute_donut_slices(&tree, root, 6);
        assert_eq!(slices.len(), 2);
        assert!((slices[0].fraction - 0.6).abs() < 1e-5);
        assert!((slices[1].fraction - 0.4).abs() < 1e-5);
    }
}
