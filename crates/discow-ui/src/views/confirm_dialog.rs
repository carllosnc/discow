use std::path::PathBuf;
use std::time::Duration;

use discow_core::NodeId;
use gpui::{
    Animation, AnimationExt, Context, Empty, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, TimedTransformation, Transformation, div,
    ease_out_quint, hsla, px, relative,
};
use gpui_component::StyledExt;

use crate::icons::{PhosphorIcon, icon};
use crate::state::{DeleteModalState, DiscowApp};
use crate::theme::{DiscowTheme, format_bytes, format_count};

impl DiscowApp {
    /// Renders the 3-stage Recycle Bin modal (Confirm -> Deleting -> Completed) when active.
    pub fn render_confirm_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(modal_state) = &self.delete_modal else {
            return Empty.into_any_element();
        };

        match modal_state {
            DeleteModalState::Confirm { targets } => {
                self.render_confirm_modal(targets, cx).into_any_element()
            }
            DeleteModalState::Deleting {
                completed,
                total_count,
                reclaimed_bytes,
                processed_bytes,
                total_bytes,
                current_item,
            } => self
                .render_deleting_modal(
                    *completed,
                    *total_count,
                    *reclaimed_bytes,
                    *processed_bytes,
                    *total_bytes,
                    current_item,
                )
                .into_any_element(),
            DeleteModalState::Completed {
                deleted_count,
                reclaimed_bytes,
                rejections,
            } => self
                .render_completed_modal(*deleted_count, *reclaimed_bytes, rejections, cx)
                .into_any_element(),
            DeleteModalState::ConfirmEmptyRecycleBin {
                item_count,
                total_bytes,
            } => self
                .render_confirm_empty_bin_modal(*item_count, *total_bytes, cx)
                .into_any_element(),
            DeleteModalState::EmptyingRecycleBin {
                completed_items,
                total_items,
                freed_bytes,
                total_bytes,
            } => self
                .render_emptying_bin_modal(
                    *completed_items,
                    *total_items,
                    *freed_bytes,
                    *total_bytes,
                )
                .into_any_element(),
            DeleteModalState::EmptiedRecycleBin {
                freed_bytes,
                item_count,
                error,
            } => self
                .render_emptied_bin_modal(*freed_bytes, *item_count, error.as_deref(), cx)
                .into_any_element(),
        }
    }

    fn render_confirm_modal(&self, targets: &[NodeId], cx: &mut Context<Self>) -> impl IntoElement {
        let Some(tree) = &self.tree else {
            return Empty.into_any_element();
        };

        let mut items: Vec<(String, u64)> = Vec::with_capacity(targets.len());
        let mut total_bytes = 0u64;

        for &id in targets {
            let node = tree.node(id);
            if !node.deleted {
                let path = tree.full_path(id).to_string_lossy().into_owned();
                total_bytes = total_bytes.saturating_add(node.size);
                items.push((path, node.size));
            }
        }

        let count = items.len();
        let subtitle = if count == 1 {
            "This item will be moved to the Windows Recycle Bin.".to_string()
        } else {
            format!(
                "{} selected items will be moved to the Windows Recycle Bin.",
                format_count(count as u64)
            )
        };

        const MAX_PREVIEW_ITEMS: usize = 80;
        let overflow_count = count.saturating_sub(MAX_PREVIEW_ITEMS);

        let mut list = div()
            .id("confirm-delete-list")
            .flex()
            .flex_col()
            .max_h(px(240.0))
            .overflow_y_scroll()
            .border_t_1()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));

        for (idx, (path, size)) in items.into_iter().take(MAX_PREVIEW_ITEMS).enumerate() {
            let mut row = div()
                .id(SharedString::from(format!("confirm-item-{idx}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .px_5()
                .py_2();

            if idx > 0 {
                row = row
                    .border_t_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));
            }

            list = list.child(
                row.child(
                    div()
                        .text_size(DiscowTheme::text_xs())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .child(path),
                )
                .child(
                    div()
                        .font_family(DiscowTheme::FONT_MONO)
                        .text_size(DiscowTheme::text_xs())
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .flex_shrink_0()
                        .child(format_bytes(size)),
                ),
            );
        }

        if overflow_count > 0 {
            list = list.child(
                div()
                    .px_5()
                    .py_2()
                    .border_t_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .child(format!(
                        "...and {} more items",
                        format_count(overflow_count as u64)
                    )),
            );
        }

        let dialog = div()
            .id("confirm-delete-dialog")
            .flex()
            .flex_col()
            .w(px(600.0))
            .max_w(relative(0.9))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .overflow_hidden()
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_5()
                    .py_4()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(icon(
                                PhosphorIcon::Trash,
                                20.0,
                                DiscowTheme::color(DiscowTheme::COLOR_DANGER),
                            ))
                            .child(
                                div()
                                    .text_size(DiscowTheme::text_xl())
                                    .font_semibold()
                                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                                    .child("Move to Recycle Bin?"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child(subtitle),
                    ),
            )
            .child(list)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .px_5()
                    .py_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(DiscowTheme::text_xs())
                                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                                    .child("Total:"),
                            )
                            .child(
                                div()
                                    .font_family(DiscowTheme::FONT_MONO)
                                    .text_size(DiscowTheme::text_xs())
                                    .font_semibold()
                                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                                    .child(format_bytes(total_bytes)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .child(render_modal_button(
                                "cancel-delete-btn",
                                "Cancel".to_string(),
                                false,
                                false,
                                cx.listener(|app, _ev, _win, cx| {
                                    app.dismiss_delete_modal(cx);
                                }),
                            ))
                            .child(render_modal_button(
                                "confirm-delete-btn",
                                "Move to Recycle Bin".to_string(),
                                true,
                                false,
                                cx.listener(|app, _ev, _win, cx| {
                                    app.confirm_delete(cx);
                                }),
                            )),
                    ),
            );

        render_modal_backdrop(
            "confirm-delete-backdrop",
            self.modal_anim_id,
            dialog,
            Some(cx.listener(|app, _ev, _win, cx| {
                app.dismiss_delete_modal(cx);
            })),
        )
        .into_any_element()
    }

    fn render_deleting_modal(
        &self,
        completed: usize,
        total_count: usize,
        reclaimed_bytes: u64,
        processed_bytes: u64,
        total_bytes: u64,
        current_item: &str,
    ) -> impl IntoElement {
        let ratio = deletion_progress_ratio(
            completed as u64,
            total_count as u64,
            processed_bytes,
            total_bytes,
        );
        let stats = format!(
            "{} / {} items · {} / {}",
            format_count(completed as u64),
            format_count(total_count as u64),
            format_bytes(reclaimed_bytes),
            format_bytes(total_bytes),
        );

        let mut dialog = div()
            .id("deleting-modal-dialog")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .w(px(440.0))
            .max_w(relative(0.9))
            .px_6()
            .py_6()
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                icon(
                    PhosphorIcon::CircleNotch,
                    30.0,
                    DiscowTheme::color(DiscowTheme::COLOR_USER),
                )
                .with_timed_transformation(TimedTransformation::rotation(
                    Duration::from_millis(850),
                    Transformation::default(),
                )),
            )
            .child(
                div()
                    .text_size(DiscowTheme::text_xl())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child("Deleting Items..."),
            )
            .child(
                div()
                    .text_center()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_md())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(stats),
            )
            .child(
                div()
                    .w(px(360.0))
                    .max_w(relative(1.0))
                    .h(px(6.0))
                    .rounded(px(3.0))
                    .overflow_hidden()
                    .bg(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .child(
                        div()
                            .h_full()
                            .w(relative(ratio))
                            .bg(DiscowTheme::color(DiscowTheme::COLOR_USER)),
                    ),
            );

        if !current_item.is_empty() {
            dialog = dialog.child(
                div()
                    .w(px(360.0))
                    .max_w(relative(1.0))
                    .text_center()
                    .truncate()
                    .text_size(DiscowTheme::text_sm())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(current_item.to_string()),
            );
        }

        render_modal_backdrop(
            "deleting-modal-backdrop",
            self.modal_anim_id,
            dialog,
            None::<fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App)>,
        )
    }

    fn render_completed_modal(
        &self,
        deleted_count: usize,
        reclaimed_bytes: u64,
        rejections: &[(PathBuf, String)],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if rejections.is_empty() {
            let summary = if deleted_count == 1 {
                format!(
                    "Moved 1 item to Recycle Bin ({} freed).",
                    format_bytes(reclaimed_bytes)
                )
            } else {
                format!(
                    "Moved {} items to Recycle Bin ({} freed).",
                    format_count(deleted_count as u64),
                    format_bytes(reclaimed_bytes)
                )
            };

            let dialog = div()
                .id("completed-delete-dialog")
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .w(px(420.0))
                .max_w(relative(0.9))
                .px_6()
                .py_6()
                .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
                .border_1()
                .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                .rounded(px(8.0))
                .on_click(|_ev, _win, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(40.0))
                        .h(px(40.0))
                        .rounded(px(999.0))
                        .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                        .border_1()
                        .border_color(DiscowTheme::color(DiscowTheme::COLOR_FREE))
                        .child(icon(
                            PhosphorIcon::Check,
                            20.0,
                            DiscowTheme::color(DiscowTheme::COLOR_FREE),
                        )),
                )
                .child(
                    div()
                        .text_size(DiscowTheme::text_xl())
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .child("Cleanup Complete"),
                )
                .child(
                    div()
                        .text_center()
                        .text_size(DiscowTheme::text_xs())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .child(summary),
                )
                .child(div().pt_2().child(render_modal_button(
                    "completed-done-btn",
                    "Done".to_string(),
                    false,
                    true,
                    cx.listener(|app, _ev, _win, cx| {
                        app.dismiss_delete_modal(cx);
                    }),
                )));

            return render_modal_backdrop(
                "completed-delete-backdrop",
                self.modal_anim_id,
                dialog,
                Some(cx.listener(|app, _ev, _win, cx| {
                    app.dismiss_delete_modal(cx);
                })),
            )
            .into_any_element();
        }

        let rejected_count = rejections.len();
        let title = if deleted_count > 0 {
            format!("Completed with {rejected_count} Rejected Item(s)")
        } else if rejected_count == 1 {
            "Recycle Bin Could Not Accept Item".to_string()
        } else {
            format!("Recycle Bin Could Not Accept {rejected_count} Items")
        };

        let subtitle = if deleted_count > 0 {
            format!(
                "Moved {} item(s) ({} freed). The items below were not deleted.",
                format_count(deleted_count as u64),
                format_bytes(reclaimed_bytes)
            )
        } else {
            "These items were not deleted. Discow never permanently deletes files.".to_string()
        };

        let mut list = div()
            .id("reject-delete-list")
            .flex()
            .flex_col()
            .max_h(px(400.0))  // Increased from 260.0 to 400.0 for better readability
            .overflow_y_scroll()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));

        for (idx, (path, reason)) in rejections.iter().enumerate() {
            let path_for_explorer = path.clone();
            let path_display = path.to_string_lossy().into_owned();

            let mut row = div()
                .id(SharedString::from(format!("reject-item-{idx}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .px_4()
                .py_2();

            if idx > 0 {
                row = row
                    .border_t_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));
            }

            list = list.child(
                row.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .text_size(DiscowTheme::text_sm())
                                .font_semibold()
                                .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                                .child(path_display),
                        )
                        .child(
                            div()
                                .text_size(DiscowTheme::text_sm())
                                .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                                .child(format_rejection_reason(reason)),
                        ),
                )
                .child(render_modal_button(
                    SharedString::from(format!("warning-open-explorer-btn-{idx}")),
                    "Open".to_string(), // Shortened from "Open in Explorer"
                    false,
                    true,
                    cx.listener(move |app, _ev, _win, cx| {
                        app.open_path_in_explorer(&path_for_explorer, cx);
                    }),
                )),
            );
        }

        let dialog = div()
            .id("reject-delete-dialog")
            .flex()
            .flex_col()
            .w(px(720.0))
            .max_w(relative(0.92))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .overflow_hidden()
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_5()
                    .py_4()
                    .border_b_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(icon(
                                PhosphorIcon::Warning,
                                20.0,
                                DiscowTheme::color(DiscowTheme::COLOR_DANGER),
                            ))
                            .child(
                                div()
                                    .text_size(DiscowTheme::text_xl())
                                    .font_semibold()
                                    .text_color(DiscowTheme::color(DiscowTheme::COLOR_DANGER))
                                    .child(title),
                            ),
                    )
                    .child(
                        div()
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child(subtitle),
                    ),
            )
            .child(list)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .child(render_modal_button(
                        "warning-close-btn",
                        "Close".to_string(),
                        false,
                        false,
                        cx.listener(|app, _ev, _win, cx| {
                            app.dismiss_delete_modal(cx);
                        }),
                    )),
            );

        render_modal_backdrop(
            "reject-delete-backdrop",
            self.modal_anim_id,
            dialog,
            Some(cx.listener(|app, _ev, _win, cx| {
                app.dismiss_delete_modal(cx);
            })),
        )
        .into_any_element()
    }

    fn render_confirm_empty_bin_modal(
        &self,
        item_count: u64,
        total_bytes: u64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let subtitle = format!(
            "Permanently delete {} item(s) ({}) from the Windows Recycle Bin? This cannot be undone.",
            format_count(item_count),
            format_bytes(total_bytes),
        );

        let dialog = div()
            .id("confirm-empty-bin-dialog")
            .flex()
            .flex_col()
            .w(px(460.0))
            .max_w(relative(0.9))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .overflow_hidden()
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_5()
                    .py_4()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(icon(
                                PhosphorIcon::Warning,
                                20.0,
                                DiscowTheme::color(DiscowTheme::COLOR_DANGER),
                            ))
                            .child(
                                div()
                                    .text_size(DiscowTheme::text_xl())
                                    .font_semibold()
                                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                                    .child("Empty Recycle Bin?"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child(subtitle),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .child(render_modal_button(
                        "cancel-empty-bin-btn",
                        "Cancel".to_string(),
                        false,
                        false,
                        cx.listener(|app, _ev, _win, cx| {
                            app.dismiss_delete_modal(cx);
                        }),
                    ))
                    .child(render_modal_button(
                        "confirm-empty-bin-btn",
                        format!("Empty ({})", format_bytes(total_bytes)),
                        true,
                        false,
                        cx.listener(|app, _ev, _win, cx| {
                            app.confirm_empty_recycle_bin(cx);
                        }),
                    )),
            );

        render_modal_backdrop(
            "confirm-empty-bin-backdrop",
            self.modal_anim_id,
            dialog,
            Some(cx.listener(|app, _ev, _win, cx| {
                app.dismiss_delete_modal(cx);
            })),
        )
    }

    fn render_emptying_bin_modal(
        &self,
        completed_items: u64,
        total_items: u64,
        freed_bytes: u64,
        total_bytes: u64,
    ) -> impl IntoElement {
        let ratio = deletion_progress_ratio(completed_items, total_items, freed_bytes, total_bytes);
        let stats = format!(
            "{} / {} items · {} / {} freed",
            format_count(completed_items),
            format_count(total_items),
            format_bytes(freed_bytes),
            format_bytes(total_bytes),
        );

        let dialog = div()
            .id("emptying-bin-dialog")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .w(px(440.0))
            .max_w(relative(0.9))
            .px_6()
            .py_6()
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                icon(
                    PhosphorIcon::CircleNotch,
                    30.0,
                    DiscowTheme::color(DiscowTheme::COLOR_USER),
                )
                .with_timed_transformation(TimedTransformation::rotation(
                    Duration::from_millis(850),
                    Transformation::default(),
                )),
            )
            .child(
                div()
                    .text_size(DiscowTheme::text_xl())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child("Emptying Recycle Bin..."),
            )
            .child(
                div()
                    .text_center()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_md())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(stats),
            )
            .child(
                div()
                    .w(px(360.0))
                    .max_w(relative(1.0))
                    .h(px(6.0))
                    .rounded(px(3.0))
                    .overflow_hidden()
                    .bg(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .child(
                        div()
                            .h_full()
                            .w(relative(ratio))
                            .bg(DiscowTheme::color(DiscowTheme::COLOR_USER)),
                    ),
            );

        render_modal_backdrop(
            "emptying-bin-backdrop",
            self.modal_anim_id,
            dialog,
            None::<fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App)>,
        )
    }

    fn render_emptied_bin_modal(
        &self,
        freed_bytes: u64,
        item_count: u64,
        error: Option<&str>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (badge_icon, badge_color, title, summary) = if let Some(err) = error {
            (
                PhosphorIcon::Warning,
                DiscowTheme::color(DiscowTheme::COLOR_DANGER),
                "Could Not Empty Recycle Bin",
                err.to_string(),
            )
        } else {
            (
                PhosphorIcon::Check,
                DiscowTheme::color(DiscowTheme::COLOR_FREE),
                "Recycle Bin Emptied",
                format!(
                    "Removed {} item(s) permanently ({} freed).",
                    format_count(item_count),
                    format_bytes(freed_bytes),
                ),
            )
        };

        let dialog = div()
            .id("emptied-bin-dialog")
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .w(px(420.0))
            .max_w(relative(0.9))
            .px_6()
            .py_6()
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(40.0))
                    .h(px(40.0))
                    .rounded(px(999.0))
                    .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                    .border_1()
                    .border_color(badge_color)
                    .child(icon(badge_icon, 20.0, badge_color)),
            )
            .child(
                div()
                    .text_size(DiscowTheme::text_xl())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(title),
            )
            .child(
                div()
                    .text_center()
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(summary),
            )
            .child(div().pt_2().child(render_modal_button(
                "emptied-bin-done-btn",
                "Done".to_string(),
                false,
                true,
                cx.listener(|app, _ev, _win, cx| {
                    app.dismiss_delete_modal(cx);
                }),
            )));

        render_modal_backdrop(
            "emptied-bin-backdrop",
            self.modal_anim_id,
            dialog,
            Some(cx.listener(|app, _ev, _win, cx| {
                app.dismiss_delete_modal(cx);
            })),
        )
    }
}

fn render_modal_backdrop(
    id: &'static str,
    anim_id: u64,
    dialog: impl IntoElement + 'static,
    on_dismiss: Option<impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>,
) -> impl IntoElement {
    let mut backdrop = div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(hsla(0.0, 0.0, 0.0, 0.68))
        .flex()
        .items_center()
        .justify_center()
        .occlude();

    if let Some(handler) = on_dismiss {
        backdrop = backdrop.on_click(handler);
    }

    backdrop
        .child(div().child(dialog).with_animation(
            SharedString::from(format!("{id}-dialog-{anim_id}")),
            Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
            |el, delta| el.opacity(0.2 + 0.8 * delta).mt(px((1.0 - delta) * 8.0)),
        ))
        .with_animation(
            SharedString::from(format!("{id}-bg-{anim_id}")),
            Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
            |el, delta| el.opacity(delta),
        )
}

fn render_modal_button(
    id: impl Into<gpui::ElementId>,
    label: String,
    danger: bool,
    primary: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let (bg, border_color): (gpui::Background, gpui::Hsla) = if danger {
        (
            DiscowTheme::danger_button_bg(),
            DiscowTheme::color(0xDC2626),
        )
    } else if primary {
        (
            DiscowTheme::primary_button_bg(),
            DiscowTheme::color(0x2563EB),
        )
    } else {
        (
            DiscowTheme::secondary_button_bg(),
            DiscowTheme::color(DiscowTheme::BORDER_SUBTLE_ACTIVE),
        )
    };

    div()
        .id(id)
        .px_5()
        .py(px(7.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(border_color)
        .bg(bg)
        .text_size(DiscowTheme::text_sm())
        .font_semibold()
        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
        .cursor_pointer()
        .hover(|s| s.opacity(0.9))
        .active(|s| s.opacity(0.75))
        .on_click(on_click)
        .child(label)
}

fn format_rejection_reason(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("0x80270028")
        || lower.contains("0x80070020")
        || lower.contains("in use by another process")
        || lower.contains("sharing violation")
    {
        return "In use by another process".to_string();
    }
    if lower.contains("0x80070005")
        || lower.contains("access is denied")
        || lower.contains("access denied")
    {
        return "Access denied".to_string();
    }
    if lower.contains("0x80070002")
        || lower.contains("0x80070003")
        || lower.contains("cannot find the file")
        || lower.contains("cannot find the path")
    {
        return "File or folder not found".to_string();
    }
    if lower.contains("0x800700ce") || lower.contains("too long") {
        return "Path too long for Recycle Bin".to_string();
    }
    if lower.contains("0x80270023") || lower.contains("too large for the recycle bin") {
        return "Too large for Recycle Bin".to_string();
    }

    if let Some(desc_idx) = raw.find("description: \"") {
        let rest = &raw[desc_idx + "description: \"".len()..];
        if let Some(end_idx) = rest.rfind('"') {
            let desc = &rest[..end_idx];
            if let Some(last_colon) = desc.rfind(": ") {
                return desc[last_colon + 2..].trim().to_string();
            }
            return desc.trim().to_string();
        }
    }

    raw.to_string()
}

fn deletion_progress_ratio(
    completed: u64,
    total_count: u64,
    processed_bytes: u64,
    total_bytes: u64,
) -> f32 {
    if total_bytes > 0 {
        (processed_bytes as f64 / total_bytes as f64).clamp(0.0, 1.0) as f32
    } else if total_count > 0 {
        (completed as f32 / total_count as f32).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::{deletion_progress_ratio, format_rejection_reason};

    #[test]
    fn format_rejection_reason_summarizes_common_windows_errors() {
        let in_use = r#"Error during a `trash` operation: Os { code: -2144927704, description: "windows error: C:\foo\bar: the destination is in use by another process (0x80270028)" }"#;
        assert_eq!(format_rejection_reason(in_use), "In use by another process");

        let denied = "Os { code: -2147024891, description: \"Access is denied. (0x80070005)\" }";
        assert_eq!(format_rejection_reason(denied), "Access denied");

        let unknown = r#"Error during a `trash` operation: Os { code: 123, description: "windows error: C:\foo: unexpected disk error" }"#;
        assert_eq!(format_rejection_reason(unknown), "unexpected disk error");
    }

    #[test]
    fn ratio_uses_bytes_when_total_bytes_nonzero() {
        // 1 of 1,682 items, but 4.34 GB of 15.7 GB already processed (~27.6%).
        let ratio = deletion_progress_ratio(1, 1682, 4_340_000_000, 15_700_000_000);
        assert!((ratio - 0.2764).abs() < 0.001);
    }

    #[test]
    fn ratio_falls_back_to_item_count_when_total_bytes_is_zero() {
        let ratio = deletion_progress_ratio(3, 10, 0, 0);
        assert!((ratio - 0.3).abs() < f32::EPSILON);
    }

    #[test]
    fn ratio_clamps_to_unit_interval() {
        assert_eq!(deletion_progress_ratio(0, 0, 0, 0), 0.0);
        assert_eq!(deletion_progress_ratio(5, 4, 200, 100), 1.0);
    }
}
