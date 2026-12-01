use std::time::Duration;

use discow_core::CapacitySegments;
use gpui::{
    Animation, AnimationExt, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, TimedTransformation, Transformation, div,
    ease_out_quint, px, relative,
};
use gpui_component::StyledExt;

use crate::icons::{PhosphorIcon, icon};
use crate::state::{ActiveTab, DiscowApp, ScanState};
use crate::theme::{DiscowTheme, format_bytes, format_count};

impl DiscowApp {
    /// Renders the top full-width action bar section for the selected drive.
    pub fn render_top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_scanning = self.is_scanning();
        let has_volumes = !self.volumes.is_empty();
        let has_tree = self.tree.is_some();

        let drive_summary = if let Some(vol) = self.selected_volume_info() {
            let drive_letter = vol.root.to_string_lossy();
            let drive_short = drive_letter.trim_end_matches('\\');
            let title = if vol.label.is_empty() {
                drive_short.to_string()
            } else {
                format!("{drive_short} {}", vol.label)
            };
            let detail = format!(
                "{} · {} free of {}",
                vol.fs_type,
                format_bytes(vol.free_bytes),
                format_bytes(vol.total_bytes)
            );

            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_1()
                .child(icon(
                    PhosphorIcon::HardDrive,
                    18.0,
                    DiscowTheme::color(DiscowTheme::COLOR_USER),
                ))
                .child(
                    div()
                        .text_size(DiscowTheme::text_lg())
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .whitespace_nowrap()
                        .child(title),
                )
                .child(
                    div()
                        .font_family(DiscowTheme::FONT_MONO)
                        .text_size(DiscowTheme::text_sm())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .whitespace_nowrap()
                        .overflow_x_hidden()
                        .child(detail),
                )
        } else {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_1()
                .child(icon(
                    PhosphorIcon::HardDrive,
                    18.0,
                    DiscowTheme::color(DiscowTheme::TEXT_DIM),
                ))
                .child(
                    div()
                        .text_size(DiscowTheme::text_md())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                        .child("No drive selected"),
                )
        };

        let mut actions = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .flex_shrink_0();

        if is_scanning {
            actions = actions.child(render_action_button(
                "cancel-scan-btn",
                PhosphorIcon::X,
                "Cancel",
                true,
                false,
                cx.listener(|app, _ev, _win, cx| {
                    app.cancel_scan(cx);
                }),
            ));
        } else {
            if has_tree {
                actions = actions.child(render_action_button(
                    "rescan-drive-btn",
                    PhosphorIcon::ArrowsClockwise,
                    "Rescan Drive",
                    has_volumes,
                    true,
                    cx.listener(|app, _ev, _win, cx| {
                        app.start_scan_drive(cx);
                    }),
                ));
            }
            actions = actions.child(render_action_button(
                "scan-folder-btn",
                PhosphorIcon::FolderOpen,
                "Scan Folder...",
                true,
                false,
                cx.listener(|app, _ev, _win, cx| {
                    app.start_scan_folder(cx);
                }),
            ));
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
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(drive_summary)
            .child(actions)
    }

    /// Renders the centered empty / scanning / error state with an inline primary Scan Drive CTA.
    pub(crate) fn render_empty_scan_state(
        &self,
        idle_icon: PhosphorIcon,
        idle_title: &'static str,
        idle_detail: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let scan_state = self.current_scan_state();
        let is_scanning = matches!(scan_state, ScanState::Scanning(_));
        let has_volumes = !self.volumes.is_empty();

        let (empty_icon, icon_color, title, detail, scan_path) = match &scan_state {
            ScanState::Scanning(progress) => (
                PhosphorIcon::CircleNotch,
                DiscowTheme::color(DiscowTheme::COLOR_USER),
                "Scanning...",
                format!(
                    "{} files · {}",
                    format_count(progress.files_scanned),
                    format_bytes(progress.bytes_scanned),
                ),
                Some(progress.current_path.display().to_string()),
            ),
            ScanState::Error(err) => (
                PhosphorIcon::Warning,
                DiscowTheme::color(DiscowTheme::COLOR_DANGER),
                "Scan failed",
                err.clone(),
                None,
            ),
            ScanState::Idle => (
                idle_icon,
                DiscowTheme::color(DiscowTheme::TEXT_DIM),
                idle_title,
                idle_detail.to_string(),
                None,
            ),
        };

        let cta = if is_scanning {
            render_action_button(
                "empty-cancel-scan-btn",
                PhosphorIcon::X,
                "Cancel Scan",
                true,
                false,
                cx.listener(|app, _ev, _win, cx| {
                    app.cancel_scan(cx);
                }),
            )
            .into_any_element()
        } else {
            render_action_button(
                "empty-scan-drive-btn",
                PhosphorIcon::MagnifyingGlass,
                "Scan Drive",
                has_volumes,
                true,
                cx.listener(|app, _ev, _win, cx| {
                    app.start_scan_drive(cx);
                }),
            )
            .into_any_element()
        };

        let icon_el = if is_scanning {
            icon(
                PhosphorIcon::CircleNotch,
                30.0,
                DiscowTheme::color(DiscowTheme::COLOR_USER),
            )
            .with_timed_transformation(TimedTransformation::rotation(
                Duration::from_millis(850),
                Transformation::default(),
            ))
            .into_any_element()
        } else {
            icon(empty_icon, 36.0, icon_color).into_any_element()
        };

        let mut container = div()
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
            .child(icon_el)
            .child(
                div()
                    .text_size(DiscowTheme::text_xl())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(title),
            )
            .child(
                div()
                    .font_family(if is_scanning {
                        DiscowTheme::FONT_MONO
                    } else {
                        DiscowTheme::FONT_FAMILY
                    })
                    .text_size(DiscowTheme::text_md())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(detail),
            );

        if let Some(path_text) = scan_path {
            container = container.child(
                div()
                    .w(px(360.0))
                    .max_w(relative(0.8))
                    .text_center()
                    .truncate()
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .child(path_text),
            );
        }

        container.child(div().pt_3().child(cta))
    }

    /// Renders the sub-header section containing navigation tabs and the current breadcrumb.
    pub fn render_sub_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let reclaimable = self.reclaimable_bytes();
        let breadcrumbs = self.breadcrumbs();

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_4()
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(self.render_nav_tab(
                        PhosphorIcon::ChartPieSlice,
                        "Overview",
                        ActiveTab::Overview,
                        None,
                        cx,
                    ))
                    .child(self.render_nav_tab(
                        PhosphorIcon::Broom,
                        "Quick Cleanup",
                        ActiveTab::QuickCleanup,
                        (reclaimable > 0).then(|| format_bytes(reclaimable)),
                        cx,
                    ))
                    .child(self.render_nav_tab(
                        PhosphorIcon::TreeStructure,
                        "Explorer",
                        ActiveTab::Explorer,
                        None,
                        cx,
                    )),
            )
            .child(self.render_breadcrumb(breadcrumbs, cx))
    }

    fn render_nav_tab(
        &self,
        tab_icon: PhosphorIcon,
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
        let icon_color = if active {
            DiscowTheme::color(DiscowTheme::COLOR_USER)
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
            .active(|s| s.opacity(0.82))
            .on_click(cx.listener(move |app, _ev, _win, cx| {
                app.set_tab(tab, cx);
            }))
            .child(icon(tab_icon, 15.0, icon_color))
            .child(
                div()
                    .text_size(DiscowTheme::text_md())
                    .font_semibold()
                    .text_color(text_color)
                    .child(label),
            );

        if let Some(badge_text) = badge {
            let badge_key = SharedString::from(format!("tab-badge-{badge_text}"));
            el = el.child(
                div()
                    .px_2()
                    .py(px(1.0))
                    .rounded(px(999.0))
                    .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_xs())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(badge_text)
                    .with_animation(
                        badge_key,
                        Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                        |badge_el, delta| badge_el.opacity(0.25 + 0.75 * delta),
                    ),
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
            if self.is_scanning() {
                return div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(10.0))
                    .py(px(3.0))
                    .rounded(px(999.0))
                    .bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                    .border_1()
                    .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                    .child(
                        icon(
                            PhosphorIcon::CircleNotch,
                            12.0,
                            DiscowTheme::color(DiscowTheme::COLOR_USER),
                        )
                        .with_timed_transformation(TimedTransformation::rotation(
                            Duration::from_millis(850),
                            Transformation::default(),
                        )),
                    )
                    .child(
                        div()
                            .text_size(DiscowTheme::text_xs())
                            .font_medium()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                            .child("Scanning..."),
                    )
                    .into_any_element();
            }
            return div()
                .text_size(DiscowTheme::text_sm())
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
                row = row.child(icon(
                    PhosphorIcon::CaretRight,
                    12.0,
                    DiscowTheme::color(DiscowTheme::TEXT_DIM),
                ));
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
                    .text_size(DiscowTheme::text_sm())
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
            match self.current_scan_state() {
                ScanState::Scanning(progress) => format!(
                    "Scanning: {} files ({}) — {}",
                    progress.files_scanned,
                    format_bytes(progress.bytes_scanned),
                    progress.current_path.display()
                ),
                ScanState::Error(err) => format!("Error: {err}"),
                ScanState::Idle => {
                    let bg_scans = self.active_scans.len();
                    let bg_suffix = if bg_scans == 1 {
                        " · 1 scan running in background".to_string()
                    } else if bg_scans > 1 {
                        format!(" · {bg_scans} scans running in background")
                    } else {
                        String::new()
                    };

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
                                "Ready — {} in {} files ({} access-denied skipped){bg_suffix}",
                                format_bytes(manageable_bytes),
                                manageable_files,
                                skipped
                            )
                        } else {
                            format!(
                                "Ready — {} in {} files{bg_suffix}",
                                format_bytes(manageable_bytes),
                                manageable_files
                            )
                        }
                    } else if let Some(msg) = &self.status_message {
                        format!("{msg}{bg_suffix}")
                    } else {
                        format!("Ready — select a drive or folder to scan{bg_suffix}")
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
            .py(px(7.0))
            .gap_4()
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
                div()
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(left_text),
            )
            .child(
                div()
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .flex_shrink_0()
                    .child(right_text),
            )
    }
}

pub(crate) fn usage_bar_color(used_ratio: f32) -> u32 {
    if used_ratio >= 0.90 {
        DiscowTheme::COLOR_DANGER
    } else if used_ratio >= 0.75 {
        DiscowTheme::COLOR_CLEANABLE
    } else {
        DiscowTheme::COLOR_USER
    }
}

pub(crate) fn render_capacity_bar(total_bytes: u64, segments: CapacitySegments) -> impl IntoElement {
    let total = total_bytes.max(1) as f32;
    let mut bar = div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(8.0))
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(DiscowTheme::color(DiscowTheme::COLOR_BAR_FREE));

    match segments {
        CapacitySegments::PreScan { used, free } => {
            let used_ratio = (used as f32 / total).clamp(0.0, 1.0);
            let fill_color = usage_bar_color(used_ratio);
            if used > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(used_ratio))
                        .bg(DiscowTheme::color(fill_color)),
                );
            }
            if free > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative((free as f32 / total).clamp(0.0, 1.0)))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_BAR_FREE)),
                );
            }
        }
        CapacitySegments::PostScan {
            manageable,
            system_and_unreadable,
            free,
        } => {
            let total_used = manageable.saturating_add(system_and_unreadable);
            let used_ratio = (total_used as f32 / total).clamp(0.0, 1.0);
            let fill_color = usage_bar_color(used_ratio);
            if manageable > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative((manageable as f32 / total).clamp(0.0, 1.0)))
                        .bg(DiscowTheme::color(fill_color)),
                );
            }
            if system_and_unreadable > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative(
                            (system_and_unreadable as f32 / total).clamp(0.0, 1.0),
                        ))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_READONLY)),
                );
            }
            if free > 0 {
                bar = bar.child(
                    div()
                        .h_full()
                        .w(relative((free as f32 / total).clamp(0.0, 1.0)))
                        .bg(DiscowTheme::color(DiscowTheme::COLOR_BAR_FREE)),
                );
            }
        }
    }

    bar
}

fn render_action_button(
    id: &'static str,
    btn_icon: PhosphorIcon,
    label: &'static str,
    enabled: bool,
    primary: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let bg: gpui::Background = if !enabled {
        DiscowTheme::color(DiscowTheme::BG_CANVAS).into()
    } else if primary {
        DiscowTheme::primary_button_bg()
    } else {
        DiscowTheme::secondary_button_bg()
    };

    let border_color = if !enabled {
        DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE)
    } else if primary {
        DiscowTheme::color(0x2563EB)
    } else {
        DiscowTheme::color(DiscowTheme::BORDER_SUBTLE_ACTIVE)
    };

    let text_color = if !enabled {
        DiscowTheme::color(DiscowTheme::TEXT_DIM)
    } else {
        DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
    };

    let mut btn = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_4()
        .py(px(7.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(border_color)
        .bg(bg)
        .text_size(DiscowTheme::text_sm())
        .font_semibold()
        .text_color(text_color)
        .child(icon(btn_icon, 14.0, text_color))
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

#[cfg(test)]
mod tests {
    use super::usage_bar_color;
    use crate::theme::DiscowTheme;

    #[test]
    fn test_usage_bar_color_thresholds() {
        assert_eq!(usage_bar_color(0.44), DiscowTheme::COLOR_USER);
        assert_eq!(usage_bar_color(0.749), DiscowTheme::COLOR_USER);
        assert_eq!(usage_bar_color(0.75), DiscowTheme::COLOR_CLEANABLE);
        assert_eq!(usage_bar_color(0.89), DiscowTheme::COLOR_CLEANABLE);
        assert_eq!(usage_bar_color(0.90), DiscowTheme::COLOR_DANGER);
        assert_eq!(usage_bar_color(0.98), DiscowTheme::COLOR_DANGER);
    }
}
