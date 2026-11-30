use discow_core::CleanableCategory;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, uniform_list,
};
use gpui_component::StyledExt;

use crate::state::{DiscowApp, ScanState};
use crate::theme::{DiscowTheme, format_bytes};

const CATEGORIES: [(CleanableCategory, &str, &str); 4] = [
    (CleanableCategory::BuildArtifacts, "Build Artifacts", "Build"),
    (CleanableCategory::WindowsTemp, "Windows Temp", "Temp"),
    (CleanableCategory::PackageCaches, "Package Caches", "Cache"),
    (CleanableCategory::Other, "Other", "Other"),
];

impl DiscowApp {
    /// Renders the Quick Cleanup tab: category summary strip, batch actions, and checkable target list.
    pub fn render_quick_cleanup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.tree.is_none() {
            return self.render_cleanup_empty(cx).into_any_element();
        }

        if self.cleanup_targets.is_empty() {
            return div()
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
                        .child("No Cleanable Targets Found"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .child("No build artifacts, temp files, or package caches were detected in this scan."),
                )
                .into_any_element();
        }

        let selected_count = self.selected_cleanup_targets.len();
        let selected_bytes = self.selected_cleanup_bytes();
        let total_count = self.cleanup_targets.len();
        let can_delete = selected_count > 0;

        let mut summary_strip = div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));

        for (idx, (category, label, _short)) in CATEGORIES.iter().enumerate() {
            let mut count = 0usize;
            let mut bytes = 0u64;
            let mut cat_selected = 0usize;
            for target in &self.cleanup_targets {
                if target.category == *category {
                    count += 1;
                    bytes = bytes.saturating_add(target.size);
                    if self.selected_cleanup_targets.contains(&target.node_id) {
                        cat_selected += 1;
                    }
                }
            }

            let all_selected = count > 0 && cat_selected == count;
            let mut cell = div()
                .id(SharedString::from(format!("cleanup-cat-{idx}")))
                .flex()
                .flex_col()
                .flex_1()
                .gap_1()
                .px_4()
                .py_3()
                .bg(if all_selected {
                    DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW)
                } else {
                    DiscowTheme::color(DiscowTheme::BG_CANVAS)
                });

            if idx > 0 {
                cell = cell
                    .border_l_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));
            }

            if count > 0 {
                let cat = *category;
                cell = cell
                    .cursor_pointer()
                    .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
                    .on_click(cx.listener(move |app, _ev, _win, cx| {
                        app.toggle_cleanup_category(cat, cx);
                    }));
            }

            summary_strip = summary_strip.child(
                cell.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(if count > 0 {
                                    DiscowTheme::color(DiscowTheme::TEXT_MUTED)
                                } else {
                                    DiscowTheme::color(DiscowTheme::TEXT_DIM)
                                })
                                .child(*label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                                .child(format!("{count}")),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(if count > 0 {
                            DiscowTheme::color(DiscowTheme::COLOR_CLEANABLE)
                        } else {
                            DiscowTheme::color(DiscowTheme::TEXT_DIM)
                        })
                        .child(format_bytes(bytes)),
                ),
            );
        }

        let toolbar = div()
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
                    .gap_2()
                    .child(render_toolbar_button(
                        "cleanup-select-all",
                        "Select All",
                        selected_count < total_count,
                        cx.listener(|app, _ev, _win, cx| {
                            app.select_all_cleanup_targets(cx);
                        }),
                    ))
                    .child(render_toolbar_button(
                        "cleanup-clear",
                        "Clear",
                        selected_count > 0,
                        cx.listener(|app, _ev, _win, cx| {
                            app.clear_cleanup_selection(cx);
                        }),
                    ))
                    .child(
                        div()
                            .pl_2()
                            .text_xs()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child(format!(
                                "{selected_count} of {total_count} selected ({})",
                                format_bytes(selected_bytes)
                            )),
                    ),
            )
            .child(render_delete_selected_button(
                selected_bytes,
                can_delete,
                cx.listener(|app, _ev, _win, cx| {
                    let ids = app.selected_cleanup_ids();
                    app.request_batch_delete(ids, cx);
                }),
            ));

        let list = uniform_list(
            "cleanup-targets-list",
            total_count,
            cx.processor(|app, range: std::ops::Range<usize>, _window, cx| {
                let mut rows = Vec::with_capacity(range.len());
                for idx in range {
                    let Some(target) = app.cleanup_targets.get(idx) else {
                        continue;
                    };
                    let node_id = target.node_id;
                    let checked = app.selected_cleanup_targets.contains(&node_id);
                    let path_str = target.path.to_string_lossy().into_owned();
                    let name = target
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path_str.clone());
                    let badge = category_short_label(target.category);
                    let size = target.size;
                    let group_name = SharedString::from(format!("cleanup-row-grp-{idx}"));

                    rows.push(
                        div()
                            .id(SharedString::from(format!("cleanup-row-{idx}")))
                            .group(group_name.clone())
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .h(px(40.0))
                            .px_4()
                            .gap_3()
                            .border_b_1()
                            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                            .bg(if checked {
                                DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW)
                            } else {
                                DiscowTheme::color(DiscowTheme::BG_CANVAS)
                            })
                            .cursor_pointer()
                            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
                            .on_click(cx.listener(move |app, _ev, _win, cx| {
                                app.toggle_cleanup_target(node_id, cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .min_w_0()
                                    .flex_1()
                                    .child(render_checkbox(checked))
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.0))
                                            .rounded(px(3.0))
                                            .border_1()
                                            .border_color(DiscowTheme::color(
                                                DiscowTheme::BORDER_HAIRLINE,
                                            ))
                                            .text_xs()
                                            .text_color(DiscowTheme::color(
                                                DiscowTheme::COLOR_CLEANABLE,
                                            ))
                                            .flex_shrink_0()
                                            .child(badge),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .min_w_0()
                                            .flex_1()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(DiscowTheme::color(
                                                        DiscowTheme::TEXT_PRIMARY,
                                                    ))
                                                    .whitespace_nowrap()
                                                    .flex_shrink_0()
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(DiscowTheme::color(
                                                        DiscowTheme::TEXT_DIM,
                                                    ))
                                                    .min_w_0()
                                                    .whitespace_nowrap()
                                                    .overflow_x_hidden()
                                                    .child(path_str),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("cleanup-open-{idx}")))
                                            .px_2()
                                            .py(px(2.0))
                                            .rounded(px(3.0))
                                            .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                                            .text_xs()
                                            .text_color(DiscowTheme::color(
                                                DiscowTheme::TEXT_MUTED,
                                            ))
                                            .cursor_pointer()
                                            .opacity(0.0)
                                            .group_hover(group_name, |s| s.opacity(1.0))
                                            .hover(|s| {
                                                s.text_color(DiscowTheme::color(
                                                    DiscowTheme::TEXT_PRIMARY,
                                                ))
                                            })
                                            .on_click(cx.listener(move |app, _ev, _win, cx| {
                                                cx.stop_propagation();
                                                app.open_node_in_explorer(node_id, cx);
                                            }))
                                            .child("Open in Explorer"),
                                    )
                                    .child(
                                        div()
                                            .w(px(76.0))
                                            .text_right()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(DiscowTheme::color(
                                                DiscowTheme::TEXT_PRIMARY,
                                            ))
                                            .child(format_bytes(size)),
                                    ),
                            ),
                    );
                }
                rows
            }),
        )
        .track_scroll(&self.cleanup_scroll_handle)
        .flex_1()
        .w_full();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(summary_strip)
            .child(toolbar)
            .child(list)
            .into_any_element()
    }

    fn render_cleanup_empty(&self, _cx: &mut Context<Self>) -> impl IntoElement {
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
                "Quick Cleanup",
                "Click Scan Drive or Scan Folder... to detect reclaimable caches and build artifacts."
                    .to_string(),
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
}

fn category_short_label(category: CleanableCategory) -> &'static str {
    for (cat, _full, short) in CATEGORIES {
        if cat == category {
            return short;
        }
    }
    "Other"
}

fn render_checkbox(checked: bool) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(14.0))
        .h(px(14.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(if checked {
            DiscowTheme::color(DiscowTheme::COLOR_CLEANABLE)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_DIM)
        })
        .bg(if checked {
            DiscowTheme::color(DiscowTheme::COLOR_CLEANABLE)
        } else {
            DiscowTheme::color(DiscowTheme::BG_CANVAS)
        })
        .text_xs()
        .font_semibold()
        .text_color(DiscowTheme::color(DiscowTheme::BG_CANVAS))
        .child(if checked { "✓" } else { "" })
}

fn render_toolbar_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let mut btn = div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(px(4.0))
        .border_1()
        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
        .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
        .text_xs()
        .font_semibold()
        .text_color(if enabled {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_DIM)
        })
        .child(label);

    if enabled {
        btn = btn
            .cursor_pointer()
            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
            .on_click(on_click);
    }

    btn
}

fn render_delete_selected_button(
    selected_bytes: u64,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let label = format!("Move Selected to Recycle Bin ({})", format_bytes(selected_bytes));
    let mut btn = div()
        .id("cleanup-delete-selected-btn")
        .px_3()
        .py_1()
        .rounded(px(4.0))
        .border_1()
        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
        .bg(if enabled {
            DiscowTheme::color(DiscowTheme::COLOR_DANGER)
        } else {
            DiscowTheme::color(DiscowTheme::BG_CANVAS)
        })
        .text_xs()
        .font_semibold()
        .text_color(if enabled {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_DIM)
        })
        .child(label);

    if enabled {
        btn = btn
            .cursor_pointer()
            .hover(|s| s.opacity(0.9))
            .on_click(on_click);
    }

    btn
}
