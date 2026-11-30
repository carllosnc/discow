use discow_core::CapacitySegments;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative,
};
use gpui_component::StyledExt;

use crate::state::{ActiveTab, DiscowApp, ScanState};
use crate::theme::{DiscowTheme, format_bytes};

impl DiscowApp {
    /// Renders the top drive strip + action buttons, sub-header navigation tabs, and breadcrumb.
    pub fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w_full()
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .child(self.render_drive_strip(cx))
            .child(self.render_sub_header(cx))
    }

    fn render_drive_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_scanning = self.is_scanning();
        let has_volumes = !self.volumes.is_empty();

        let mut volumes_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .flex_1()
            .min_w_0()
            .overflow_x_hidden();

        for idx in 0..self.volumes.len() {
            volumes_row = volumes_row.child(self.render_drive_pill(idx, cx));
        }

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_4()
            .py_2()
            .gap_4()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(volumes_row)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(render_action_button(
                        "scan-drive-btn",
                        "Scan Drive",
                        !is_scanning && has_volumes,
                        true,
                        cx.listener(|app, _ev, _win, cx| {
                            app.start_scan_drive(cx);
                        }),
                    ))
                    .child(render_action_button(
                        "scan-folder-btn",
                        "Scan Folder...",
                        !is_scanning,
                        false,
                        cx.listener(|app, _ev, _win, cx| {
                            app.start_scan_folder(cx);
                        }),
                    ))
                    .child(render_action_button(
                        "cancel-scan-btn",
                        "Cancel",
                        is_scanning,
                        false,
                        cx.listener(|app, _ev, _win, cx| {
                            app.cancel_scan(cx);
                        }),
                    )),
            )
    }

    fn render_drive_pill(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let vol = &self.volumes[index];
        let selected = index == self.selected_volume;
        let drive_letter = vol.root.to_string_lossy();
        let drive_short = drive_letter.trim_end_matches('\\');
        let title = if vol.label.is_empty() {
            drive_short.to_string()
        } else {
            format!("{drive_short} {}", vol.label)
        };
        let capacity_label = format!(
            "{} free / {}",
            format_bytes(vol.free_bytes),
            format_bytes(vol.total_bytes)
        );

        let segments = self
            .volume_segments(index)
            .unwrap_or_else(|| vol.segments(None));

        let border_color = if selected {
            DiscowTheme::color(DiscowTheme::COLOR_USER)
        } else {
            gpui::transparent_black()
        };

        let text_color = if selected {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_MUTED)
        };

        div()
            .id(("drive-pill", index))
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_1()
            .min_w(px(148.0))
            .border_b_2()
            .border_color(border_color)
            .cursor_pointer()
            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
            .on_click(cx.listener(move |app, _ev, _win, cx| {
                app.select_volume(index, cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(text_color)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                            .child(vol.fs_type.clone()),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(capacity_label),
            )
            .child(render_capacity_bar(vol.total_bytes, segments))
    }

    fn render_sub_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let reclaimable = self.reclaimable_bytes();
        let breadcrumbs = self.breadcrumbs();

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_4()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(self.render_nav_tab("Overview", ActiveTab::Overview, None, cx))
                    .child(self.render_nav_tab(
                        "Quick Cleanup",
                        ActiveTab::QuickCleanup,
                        (reclaimable > 0).then(|| format_bytes(reclaimable)),
                        cx,
                    ))
                    .child(self.render_nav_tab("Explorer", ActiveTab::Explorer, None, cx)),
            )
            .child(self.render_breadcrumb(breadcrumbs, cx))
    }

    fn render_nav_tab(
        &self,
        label: &'static str,
        tab: ActiveTab,
        badge: Option<String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.active_tab == tab;
        let border_color = if active {
            DiscowTheme::color(DiscowTheme::COLOR_USER)
        } else {
            gpui::transparent_black()
        };
        let text_color = if active {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_MUTED)
        };

        let mut el = div()
            .id(SharedString::from(format!("tab-{label}")))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_2()
            .border_color(border_color)
            .cursor_pointer()
            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
            .on_click(cx.listener(move |app, _ev, _win, cx| {
                app.set_tab(tab, cx);
            }))
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(text_color)
                    .child(label),
            );

        if let Some(badge_text) = badge {
            el = el.child(
                div()
                    .px_2()
                    .py(px(1.0))
                    .rounded(px(999.0))
                    .bg(DiscowTheme::color(DiscowTheme::COLOR_CLEANABLE))
                    .text_xs()
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::BG_CANVAS))
                    .child(badge_text),
            );
        }

        el
    }

    fn render_breadcrumb(
        &self,
        breadcrumbs: Vec<(discow_core::NodeId, String)>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if breadcrumbs.is_empty() {
            return div()
                .text_xs()
                .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                .child("No scan loaded")
                .into_any_element();
        }

        let len = breadcrumbs.len();
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .min_w_0()
            .overflow_x_hidden();

        for (idx, (node_id, name)) in breadcrumbs.into_iter().enumerate() {
            if idx > 0 {
                row = row.child(
                    div()
                        .text_xs()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                        .child(">"),
                );
            }

            let is_last = idx + 1 == len;
            let text_color = if is_last {
                DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
            } else {
                DiscowTheme::color(DiscowTheme::TEXT_MUTED)
            };

            row = row.child(
                div()
                    .id(("crumb", idx))
                    .px_1()
                    .py(px(2.0))
                    .rounded(px(3.0))
                    .text_xs()
                    .text_color(text_color)
                    .cursor_pointer()
                    .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
                    .on_click(cx.listener(move |app, _ev, _win, cx| {
                        app.navigate_to(node_id, cx);
                    }))
                    .child(name),
            );
        }

        row.into_any_element()
    }

    /// Renders the bottom status bar separated by a 1px hairline border.
    pub fn render_status_bar(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let left_text = if self.is_deleting {
            self.status_message
                .clone()
                .unwrap_or_else(|| "Moving items to Recycle Bin...".to_string())
        } else {
            match &self.scan_state {
                ScanState::Scanning(progress) => format!(
                    "Scanning: {} files ({}) — {}",
                    progress.files_scanned,
                    format_bytes(progress.bytes_scanned),
                    progress.current_path.display()
                ),
                ScanState::Error(err) => format!("Error: {err}"),
                ScanState::Idle => {
                    if let Some(tree) = &self.tree {
                        let manageable_bytes = tree.manageable_bytes();
                        let manageable_files = tree.manageable_file_count();
                        let skipped = self
                            .last_progress
                            .as_ref()
                            .map(|p| p.skipped_access_denied)
                            .unwrap_or(0);
                        if skipped > 0 {
                            format!(
                                "Ready — {} in {} files ({} access-denied skipped)",
                                format_bytes(manageable_bytes),
                                manageable_files,
                                skipped
                            )
                        } else {
                            format!(
                                "Ready — {} in {} files",
                                format_bytes(manageable_bytes),
                                manageable_files
                            )
                        }
                    } else if let Some(msg) = &self.status_message {
                        msg.clone()
                    } else {
                        "Ready — select a drive or folder to scan".to_string()
                    }
                }
            }
        };

        let right_text = self
            .selected_volume_info()
            .map(|v| {
                format!(
                    "{} ({}) — {} free",
                    v.root.display(),
                    v.fs_type,
                    format_bytes(v.free_bytes)
                )
            })
            .unwrap_or_default();

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_4()
            .py_1()
            .gap_4()
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_t_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
                div()
                    .text_xs()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .min_w_0()
                    .overflow_x_hidden()
                    .child(left_text),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .flex_shrink_0()
                    .child(right_text),
            )
    }
}

fn render_capacity_bar(total_bytes: u64, segments: CapacitySegments) -> impl IntoElement {
    let total = total_bytes.max(1) as f32;
    let mut bar = div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(4.0))
        .rounded(px(2.0))
        .overflow_hidden()
        .bg(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));

    match segments {
        CapacitySegments::PreScan { used, free } => {
            if used > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(used as f32 / total))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_USER)),
                );
            }
            if free > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(free as f32 / total))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_FREE)),
                );
            }
        }
        CapacitySegments::PostScan {
            manageable,
            system_and_unreadable,
            free,
        } => {
            if manageable > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(manageable as f32 / total))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_USER)),
                );
            }
            if system_and_unreadable > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(system_and_unreadable as f32 / total))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_READONLY)),
                );
            }
            if free > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(free as f32 / total))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_FREE)),
                );
            }
        }
    }

    bar
}

fn render_action_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    primary: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let bg = if !enabled {
        DiscowTheme::color(DiscowTheme::BG_CANVAS)
    } else if primary {
        DiscowTheme::color(DiscowTheme::COLOR_USER)
    } else {
        DiscowTheme::color(DiscowTheme::BG_HOVER)
    };

    let text_color = if !enabled {
        DiscowTheme::color(DiscowTheme::TEXT_DIM)
    } else {
        DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
    };

    let mut btn = div()
        .id(id)
        .px_3()
        .py_1()
        .rounded(px(4.0))
        .border_1()
        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
        .bg(bg)
        .text_xs()
        .font_semibold()
        .text_color(text_color)
        .child(label);

    if enabled {
        btn = btn
            .cursor_pointer()
            .hover(|s| {
                if primary {
                    s.opacity(0.9)
                } else {
                    s.bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                }
            })
            .on_click(on_click);
    }

    btn
}
