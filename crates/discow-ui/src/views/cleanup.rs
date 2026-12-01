use std::time::Duration;

use discow_core::CleanableCategory;
use gpui::{
    Animation, AnimationExt, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, ease_out_quint, px, uniform_list,
};
use gpui_component::StyledExt;

use crate::icons::{PhosphorIcon, icon};
use crate::state::DiscowApp;
use crate::theme::{DiscowTheme, format_bytes, format_count};

const CATEGORIES: [(CleanableCategory, &str, &str); 4] = [
    (CleanableCategory::BuildArtifacts, "Build Artifacts", "Build"),
    (CleanableCategory::WindowsTemp, "Windows Temp", "Temp"),
    (CleanableCategory::PackageCaches, "Package Caches", "Cache"),
    (CleanableCategory::AppCaches, "App & Browser", "App"),
];

impl DiscowApp {
    /// Renders the Quick Cleanup tab: selectable/filterable category cards, toolbar, list, and bottom action bar.
    pub fn render_quick_cleanup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.tree.is_none() {
            return self.render_cleanup_empty(cx).into_any_element();
        }

        if self.cleanup_targets.is_empty() {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .justify_center()
                .gap_2()
                .p_6()
                .rounded(px(DiscowTheme::SECTION_RADIUS))
                .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
                .border_1()
                .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                .child(icon(
                    PhosphorIcon::Broom,
                    36.0,
                    DiscowTheme::color(DiscowTheme::TEXT_DIM),
                ))
                .child(
                    div()
                        .text_size(DiscowTheme::text_xl())
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .child("No Cleanable Targets Found"),
                )
                .child(
                    div()
                        .text_size(DiscowTheme::text_md())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .child("No caches or build artifacts found."),
                )
                .into_any_element();
        }

        let selected_count = self.selected_cleanup_targets.len();
        let selected_bytes = self.selected_cleanup_bytes();
        let total_count = self.cleanup_targets.len();
        let can_delete = selected_count > 0 && !self.is_deleting;
        let active_filter = self.cleanup_category_filter;

        let visible_indices: Vec<usize> = self
            .cleanup_targets
            .iter()
            .enumerate()
            .filter(|(_, t)| active_filter.is_none() || active_filter == Some(t.category))
            .map(|(idx, _)| idx)
            .collect();
        let visible_count = visible_indices.len();
        let all_visible_selected = visible_count > 0
            && visible_indices.iter().all(|&idx| {
                self.selected_cleanup_targets
                    .contains(&self.cleanup_targets[idx].node_id)
            });

        let mut summary_strip = div()
            .flex()
            .flex_row()
            .items_stretch()
            .w_full()
            .gap(px(DiscowTheme::SECTION_GAP));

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
            let some_selected = cat_selected > 0 && cat_selected < count;
            let is_filtered = active_filter == Some(*category);
            let cat = *category;

            let border_color = if is_filtered {
                DiscowTheme::color(DiscowTheme::BORDER_SUBTLE_ACTIVE)
            } else {
                DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE)
            };

            let bg_color = if is_filtered {
                DiscowTheme::color(DiscowTheme::BG_HOVER)
            } else {
                DiscowTheme::color(DiscowTheme::BG_CANVAS)
            };

            let mut card = div()
                .id(SharedString::from(format!("cleanup-cat-{idx}")))
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_2()
                .px_4()
                .py_3()
                .rounded(px(DiscowTheme::SECTION_RADIUS))
                .border_1()
                .border_color(border_color)
                .bg(bg_color);

            if count > 0 {
                card = card
                    .cursor_pointer()
                    .hover(|s| {
                        if is_filtered {
                            s
                        } else {
                            s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                        }
                    })
                    .active(|s| s.opacity(0.86))
                    .on_click(cx.listener(move |app, _ev, _win, cx| {
                        app.toggle_cleanup_filter(cat, cx);
                    }));
            }

            let mut checkbox_btn = div()
                .id(SharedString::from(format!("cleanup-cat-check-{idx}")))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0();

            if count > 0 {
                checkbox_btn = checkbox_btn
                    .cursor_pointer()
                    .on_click(cx.listener(move |app, _ev, _win, cx| {
                        cx.stop_propagation();
                        app.toggle_cleanup_category(cat, cx);
                    }))
                    .child(render_category_checkbox(all_selected, some_selected));
            } else {
                checkbox_btn = checkbox_btn.child(render_category_checkbox(false, false));
            }

            let top_right = if is_filtered {
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(999.0))
                    .bg(DiscowTheme::color(DiscowTheme::COLOR_USER))
                    .text_size(px(11.0))
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .flex_shrink_0()
                    .child("Filtered")
                    .into_any_element()
            } else {
                div()
                    .px(px(7.0))
                    .py(px(1.0))
                    .rounded(px(999.0))
                    .bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .flex_shrink_0()
                    .child(format_count(count as u64))
                    .into_any_element()
            };

            let selection_label = if count == 0 {
                "Empty".to_string()
            } else if cat_selected == 0 {
                "None selected".to_string()
            } else if all_selected {
                format!("All {count} selected")
            } else {
                format!("{cat_selected}/{count} selected")
            };

            summary_strip = summary_strip.child(
                card.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .flex_1()
                                .child(checkbox_btn)
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(DiscowTheme::text_sm())
                                        .font_semibold()
                                        .text_color(if count > 0 {
                                            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
                                        } else {
                                            DiscowTheme::color(DiscowTheme::TEXT_DIM)
                                        })
                                        .child(*label),
                                ),
                        )
                        .child(top_right),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .font_family(DiscowTheme::FONT_MONO)
                                .text_size(DiscowTheme::text_lg())
                                .font_semibold()
                                .text_color(if count > 0 {
                                    DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
                                } else {
                                    DiscowTheme::color(DiscowTheme::TEXT_DIM)
                                })
                                .child(format_bytes(bytes)),
                        )
                        .child(
                            div()
                                .text_size(DiscowTheme::text_xs())
                                .text_color(if cat_selected > 0 {
                                    DiscowTheme::color(DiscowTheme::TEXT_MUTED)
                                } else {
                                    DiscowTheme::color(DiscowTheme::TEXT_DIM)
                                })
                                .child(selection_label),
                        ),
                ),
            );
        }

        let select_all_label = if active_filter.is_some() {
            "Select Visible"
        } else {
            "Select All"
        };

        let mut toolbar = div()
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
                        PhosphorIcon::CheckSquare,
                        select_all_label,
                        !all_visible_selected && visible_count > 0,
                        cx.listener(|app, _ev, _win, cx| {
                            app.select_all_cleanup_targets(cx);
                        }),
                    ))
                    .child(render_toolbar_button(
                        "cleanup-clear",
                        PhosphorIcon::XCircle,
                        "Clear",
                        selected_count > 0,
                        cx.listener(|app, _ev, _win, cx| {
                            app.clear_cleanup_selection(cx);
                        }),
                    ))
                    .child(
                        div()
                            .pl_2()
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                            .child(format!(
                                "Showing {} of {} items",
                                format_count(visible_count as u64),
                                format_count(total_count as u64)
                            )),
                    ),
            );

        if let Some(cat) = active_filter {
            toolbar = toolbar.child(
                div()
                    .id("cleanup-clear-filter-chip")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py(px(3.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_SUBTLE_ACTIVE))
                    .bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                    .text_size(DiscowTheme::text_xs())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.88))
                    .active(|s| s.opacity(0.75))
                    .on_click(cx.listener(|app, _ev, _win, cx| {
                        app.clear_cleanup_filter(cx);
                    }))
                    .child(format!("Filter: {}", category_full_label(cat)))
                    .child(icon(
                        PhosphorIcon::X,
                        12.0,
                        DiscowTheme::color(DiscowTheme::TEXT_MUTED),
                    )),
            );
        }

        let list = uniform_list(
            "cleanup-targets-list",
            visible_count,
            cx.processor(move |app, range: std::ops::Range<usize>, _window, cx| {
                let mut rows = Vec::with_capacity(range.len());
                for row_idx in range {
                    let Some(&target_idx) = visible_indices.get(row_idx) else {
                        continue;
                    };
                    let Some(target) = app.cleanup_targets.get(target_idx) else {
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
                    let group_name = SharedString::from(format!("cleanup-row-grp-{target_idx}"));

                    rows.push(
                        div()
                            .id(SharedString::from(format!("cleanup-row-{target_idx}")))
                            .group(group_name.clone())
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .h(px(44.0))
                            .px_4()
                            .gap_3()
                            .border_b_1()
                            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                            .bg(if checked {
                                DiscowTheme::color(DiscowTheme::BG_SELECTED_ROW)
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
                                    .child(render_checkbox(node_id.0 as usize, checked))
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                                            .border_1()
                                            .border_color(DiscowTheme::color(
                                                DiscowTheme::BORDER_HAIRLINE,
                                            ))
                                            .text_size(DiscowTheme::text_xs())
                                            .text_color(DiscowTheme::color(
                                                DiscowTheme::TEXT_MUTED,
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
                                                    .text_size(DiscowTheme::text_sm())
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
                                                    .text_size(DiscowTheme::text_xs())
                                                    .text_color(DiscowTheme::color(
                                                        DiscowTheme::TEXT_DIM,
                                                    ))
                                                    .min_w_0()
                                                    .flex_1()
                                                    .truncate()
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
                                            .id(SharedString::from(format!(
                                                "cleanup-open-{target_idx}"
                                            )))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1()
                                            .px_3()
                                            .py(px(3.0))
                                            .rounded(px(999.0))
                                            .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                                            .text_size(DiscowTheme::text_xs())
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
                                            .child(icon(
                                                PhosphorIcon::ArrowSquareOut,
                                                12.0,
                                                DiscowTheme::color(DiscowTheme::TEXT_MUTED),
                                            ))
                                            .child("Open in Explorer"),
                                    )
                                    .child(
                                        div()
                                            .w(px(88.0))
                                            .text_right()
                                            .font_family(DiscowTheme::FONT_MONO)
                                            .text_size(DiscowTheme::text_sm())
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

        let bottom_summary = if selected_count > 0 {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(DiscowTheme::text_sm())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .child(format!(
                            "{} of {} selected",
                            format_count(selected_count as u64),
                            format_count(total_count as u64)
                        )),
                )
                .child(
                    div()
                        .text_size(DiscowTheme::text_sm())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                        .child("·"),
                )
                .child(
                    div()
                        .font_family(DiscowTheme::FONT_MONO)
                        .text_size(DiscowTheme::text_md())
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .child(format!("{} to free", format_bytes(selected_bytes))),
                )
        } else {
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div()
                        .text_size(DiscowTheme::text_sm())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                        .child("Select items above to move them to the Recycle Bin."),
                )
        };

        let bottom_bar = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_4()
            .py_3()
            .gap_4()
            .bg(DiscowTheme::color(DiscowTheme::BG_SIDEBAR))
            .border_t_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(bottom_summary)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(render_delete_selected_button(
                        selected_bytes,
                        can_delete,
                        cx.listener(|app, _ev, _win, cx| {
                            let ids = app.selected_cleanup_ids();
                            app.request_batch_delete(ids, cx);
                        }),
                    )),
            );

        let list_section = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .overflow_hidden()
            .child(toolbar)
            .child(list)
            .child(bottom_bar);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(DiscowTheme::SECTION_GAP))
            .child(summary_strip)
            .child(list_section)
            .into_any_element()
    }

    fn render_cleanup_empty(&self, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_empty_scan_state(
            PhosphorIcon::Broom,
            "Quick Cleanup",
            "Find caches and build artifacts to clean.",
            cx,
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

fn category_full_label(category: CleanableCategory) -> &'static str {
    for (cat, full, _short) in CATEGORIES {
        if cat == category {
            return full;
        }
    }
    "Other"
}

fn render_category_checkbox(all_selected: bool, some_selected: bool) -> impl IntoElement {
    let active = all_selected || some_selected;
    let mut box_el = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.0))
        .h(px(16.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if active {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_DIM)
        })
        .bg(if all_selected {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::BG_CANVAS)
        });

    if all_selected {
        box_el = box_el.child(icon(
            PhosphorIcon::Check,
            11.0,
            DiscowTheme::color(DiscowTheme::BG_CANVAS),
        ));
    } else if some_selected {
        box_el = box_el.child(
            div()
                .w(px(8.0))
                .h(px(2.0))
                .rounded(px(1.0))
                .bg(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)),
        );
    }

    box_el
}

fn render_checkbox(id: usize, checked: bool) -> impl IntoElement {
    let mut box_el = div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(15.0))
        .h(px(15.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(if checked {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_DIM)
        })
        .bg(if checked {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::BG_CANVAS)
        });

    if checked {
        box_el = box_el.child(
            icon(
                PhosphorIcon::Check,
                11.0,
                DiscowTheme::color(DiscowTheme::BG_CANVAS),
            )
            .with_animation(
                ("cleanup-check-pop", id),
                Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
                |el, delta| el.opacity(0.2 + 0.8 * delta),
            ),
        );
    }

    box_el
}

fn render_toolbar_button(
    id: &'static str,
    btn_icon: PhosphorIcon,
    label: &'static str,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let text_color = if enabled {
        DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
    } else {
        DiscowTheme::color(DiscowTheme::TEXT_DIM)
    };

    let mut btn = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_4()
        .py(px(6.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
        .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
        .text_size(DiscowTheme::text_sm())
        .font_semibold()
        .text_color(text_color)
        .child(icon(btn_icon, 14.0, text_color))
        .child(label);

    if enabled {
        btn = btn
            .cursor_pointer()
            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
            .active(|s| s.opacity(0.78))
            .on_click(on_click);
    }

    btn
}

fn render_delete_selected_button(
    selected_bytes: u64,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let label = if selected_bytes > 0 {
        format!("Move to Recycle Bin ({})", format_bytes(selected_bytes))
    } else {
        "Move to Recycle Bin".to_string()
    };
    let text_color = if enabled {
        DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
    } else {
        DiscowTheme::color(DiscowTheme::TEXT_DIM)
    };

    let bg: gpui::Background = if enabled {
        DiscowTheme::danger_button_bg()
    } else {
        DiscowTheme::color(DiscowTheme::BG_CANVAS).into()
    };

    let mut btn = div()
        .id("cleanup-delete-selected-btn")
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_5()
        .py(px(8.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(if enabled {
            DiscowTheme::color(0xDC2626)
        } else {
            DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE)
        })
        .bg(bg)
        .text_size(DiscowTheme::text_sm())
        .font_semibold()
        .text_color(text_color)
        .child(icon(PhosphorIcon::Trash, 15.0, text_color))
        .child(label);

    if enabled {
        btn = btn
            .cursor_pointer()
            .hover(|s| s.opacity(0.9))
            .active(|s| s.opacity(0.76))
            .on_click(on_click);
    }

    btn
}
