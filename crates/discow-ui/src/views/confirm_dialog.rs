use gpui::{
    Context, Empty, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, hsla, px, relative,
};
use gpui_component::StyledExt;

use crate::state::{DeleteWarning, DiscowApp, PendingDelete};
use crate::theme::{DiscowTheme, format_bytes};

impl DiscowApp {
    /// Renders the Recycle Bin confirmation or rejection warning modal overlay when active.
    pub fn render_confirm_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(warning) = &self.delete_warning {
            return self.render_rejection_modal(warning, cx).into_any_element();
        }
        if let Some(pending) = &self.pending_delete {
            return self.render_confirm_modal(pending, cx).into_any_element();
        }
        Empty.into_any_element()
    }

    fn render_confirm_modal(
        &self,
        pending: &PendingDelete,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(tree) = &self.tree else {
            return Empty.into_any_element();
        };

        let mut items: Vec<(String, u64)> = Vec::with_capacity(pending.targets.len());
        let mut total_bytes = 0u64;

        for &id in &pending.targets {
            let node = tree.node(id);
            if !node.deleted {
                let path = tree.full_path(id).to_string_lossy().into_owned();
                total_bytes = total_bytes.saturating_add(node.size);
                items.push((path, node.size));
            }
        }

        let count = items.len();
        let subtitle = if count == 1 {
            "Move this item to the Windows Recycle Bin? Nothing is permanently deleted.".to_string()
        } else {
            format!(
                "Move {count} selected items to the Windows Recycle Bin? Nothing is permanently deleted."
            )
        };

        let mut list = div()
            .id("confirm-delete-list")
            .flex()
            .flex_col()
            .max_h(px(240.0))
            .overflow_y_scroll()
            .border_t_1()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));

        for (idx, (path, size)) in items.into_iter().enumerate() {
            let mut row = div()
                .id(SharedString::from(format!("confirm-item-{idx}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2();

            if idx > 0 {
                row = row
                    .border_t_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));
            }

            list = list.child(
                row.child(
                    div()
                        .text_xs()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .min_w_0()
                        .flex_1()
                        .overflow_x_hidden()
                        .child(path),
                )
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .flex_shrink_0()
                        .child(format_bytes(size)),
                ),
            );
        }

        let confirm_label = format!("Move to Recycle Bin ({})", format_bytes(total_bytes));

        let dialog = div()
            .id("confirm-delete-dialog")
            .flex()
            .flex_col()
            .w(px(540.0))
            .max_w(relative(0.9))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(6.0))
            .overflow_hidden()
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                            .child("Move to Recycle Bin?"),
                    )
                    .child(
                        div()
                            .text_xs()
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
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child(format!("Total to reclaim: {}", format_bytes(total_bytes))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(render_modal_button(
                                "cancel-delete-btn",
                                "Cancel".to_string(),
                                false,
                                false,
                                cx.listener(|app, _ev, _win, cx| {
                                    app.cancel_delete(cx);
                                }),
                            ))
                            .child(render_modal_button(
                                "confirm-delete-btn",
                                confirm_label,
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
            dialog,
            cx.listener(|app, _ev, _win, cx| {
                app.cancel_delete(cx);
            }),
        )
        .into_any_element()
    }

    fn render_rejection_modal(
        &self,
        warning: &DeleteWarning,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let count = warning.rejections.len();
        let title = if count == 1 {
            "Recycle Bin Could Not Accept Item".to_string()
        } else {
            format!("Recycle Bin Could Not Accept {count} Items")
        };
        let subtitle = if count == 1 {
            "The item was not deleted. Discow never permanently deletes files."
        } else {
            "These items were not deleted. Discow never permanently deletes files."
        };

        let mut list = div()
            .id("reject-delete-list")
            .flex()
            .flex_col()
            .max_h(px(260.0))
            .overflow_y_scroll()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));

        for (idx, (path, reason)) in warning.rejections.iter().enumerate() {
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
                                .text_xs()
                                .font_semibold()
                                .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                                .overflow_x_hidden()
                                .child(path_display),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                                .child(format!("Reason: {reason}")),
                        ),
                )
                .child(render_modal_button(
                    SharedString::from(format!("warning-open-explorer-btn-{idx}")),
                    "Open in Explorer".to_string(),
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
            .w(px(560.0))
            .max_w(relative(0.9))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .rounded(px(6.0))
            .overflow_hidden()
            .on_click(|_ev, _win, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::COLOR_DANGER))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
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
                            app.dismiss_delete_warning(cx);
                        }),
                    )),
            );

        render_modal_backdrop(
            "reject-delete-backdrop",
            dialog,
            cx.listener(|app, _ev, _win, cx| {
                app.dismiss_delete_warning(cx);
            }),
        )
    }
}

fn render_modal_backdrop(
    id: &'static str,
    dialog: impl IntoElement,
    on_dismiss: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(hsla(0.0, 0.0, 0.0, 0.68))
        .flex()
        .items_center()
        .justify_center()
        .occlude()
        .on_click(on_dismiss)
        .child(dialog)
}

fn render_modal_button(
    id: impl Into<gpui::ElementId>,
    label: String,
    danger: bool,
    primary: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let bg = if danger {
        DiscowTheme::color(DiscowTheme::COLOR_DANGER)
    } else if primary {
        DiscowTheme::color(DiscowTheme::COLOR_USER)
    } else {
        DiscowTheme::color(DiscowTheme::BG_HOVER)
    };

    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded(px(4.0))
        .border_1()
        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
        .bg(bg)
        .text_xs()
        .font_semibold()
        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
        .cursor_pointer()
        .hover(|s| s.opacity(0.9))
        .on_click(on_click)
        .child(label)
}
