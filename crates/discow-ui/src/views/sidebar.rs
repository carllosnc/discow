use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, TimedTransformation, Transformation, div, ease_out_quint,
    percentage, px,
};
use gpui_component::StyledExt;

use crate::icons::{PhosphorIcon, icon};
use crate::state::DiscowApp;
use crate::theme::{DiscowTheme, format_bytes, format_count};
use crate::views::header::render_capacity_bar;

impl DiscowApp {
    /// Renders the left sidebar listing all detected drives/volumes.
    pub fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total_free: u64 = self.volumes.iter().map(|v| v.free_bytes).sum();
        let drive_count = self.volumes.len();

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_3()
            .py_3()
            .border_b_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(icon(
                        PhosphorIcon::HardDrive,
                        15.0,
                        DiscowTheme::color(DiscowTheme::TEXT_MUTED),
                    ))
                    .child(
                        div()
                            .text_size(DiscowTheme::text_xs())
                            .font_semibold()
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child("DRIVES"),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(1.0))
                            .rounded(px(999.0))
                            .bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                            .font_family(DiscowTheme::FONT_MONO)
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                            .child(format!("{drive_count}")),
                    ),
            )
            .child({
                let refresh_icon = icon(
                    PhosphorIcon::ArrowsClockwise,
                    15.0,
                    DiscowTheme::color(DiscowTheme::TEXT_MUTED),
                );
                let animated_refresh = if self.refresh_anim_id > 0 {
                    refresh_icon
                        .with_animation(
                            ("sidebar-refresh-spin", self.refresh_anim_id as usize),
                            Animation::new(Duration::from_millis(420))
                                .with_easing(ease_out_quint()),
                            |svg_el, delta| {
                                svg_el.with_transformation(Transformation::rotate(percentage(
                                    delta.clamp(0.0, 1.0),
                                )))
                            },
                        )
                        .into_any_element()
                } else {
                    refresh_icon.into_any_element()
                };

                div()
                    .id("sidebar-refresh-drives")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded(px(999.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)))
                    .active(|s| {
                        s.bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                            .opacity(0.8)
                    })
                    .on_click(cx.listener(|app, _ev, _win, cx| {
                        app.refresh_volumes(cx);
                    }))
                    .child(animated_refresh)
            });

        let mut list = div()
            .id("sidebar-drives-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p_2()
            .gap_1();

        if self.volumes.is_empty() {
            list = list.child(
                div()
                    .px_3()
                    .py_4()
                    .text_size(DiscowTheme::text_sm())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .child("No drives detected"),
            );
        } else {
            for idx in 0..self.volumes.len() {
                list = list.child(self.render_sidebar_drive_item(idx, cx));
            }
        }

        let footer_label = if drive_count == 1 {
            format!("1 drive · {} free", format_bytes(total_free))
        } else {
            format!("{drive_count} drives · {} free", format_bytes(total_free))
        };

        let footer = div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .text_size(DiscowTheme::text_xs())
            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
            .child(footer_label);

        let drives_section = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .bg(DiscowTheme::color(DiscowTheme::BG_SIDEBAR))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .overflow_hidden()
            .child(header)
            .child(list)
            .child(footer);

        div()
            .flex()
            .flex_col()
            .w(px(268.0))
            .flex_shrink_0()
            .h_full()
            .gap(px(DiscowTheme::SECTION_GAP))
            .child(drives_section)
            .child(self.render_recycle_bin_section(cx))
    }

    fn render_recycle_bin_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_items = self.recycle_bin.item_count > 0 || self.recycle_bin.total_bytes > 0;
        let can_empty = has_items && !self.is_deleting;

        let size_label = if has_items {
            format_bytes(self.recycle_bin.total_bytes)
        } else {
            "Empty".to_string()
        };

        let items_label = if self.recycle_bin.item_count == 1 {
            "1 item".to_string()
        } else {
            format!("{} items", format_count(self.recycle_bin.item_count))
        };

        let btn_bg: gpui::Background = if can_empty {
            DiscowTheme::danger_button_bg()
        } else {
            DiscowTheme::color(DiscowTheme::BG_CANVAS).into()
        };
        let btn_border = if can_empty {
            DiscowTheme::color(0xDC2626)
        } else {
            DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE)
        };
        let btn_text = if can_empty {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_DIM)
        };

        let mut empty_btn = div()
            .id("sidebar-empty-recycle-bin-btn")
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap_2()
            .w_full()
            .px_4()
            .py(px(7.0))
            .rounded(px(999.0))
            .border_1()
            .border_color(btn_border)
            .bg(btn_bg)
            .text_size(DiscowTheme::text_sm())
            .font_semibold()
            .text_color(btn_text)
            .child(icon(PhosphorIcon::Trash, 14.0, btn_text))
            .child("Empty Recycle Bin");

        if can_empty {
            empty_btn = empty_btn
                .cursor_pointer()
                .hover(|s| s.opacity(0.9))
                .active(|s| s.opacity(0.76))
                .on_click(cx.listener(|app, _ev, _win, cx| {
                    app.request_empty_recycle_bin(cx);
                }));
        }

        div()
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .p_3()
            .gap_3()
            .rounded(px(DiscowTheme::SECTION_RADIUS))
            .bg(DiscowTheme::color(DiscowTheme::BG_SIDEBAR))
            .border_1()
            .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
            .child(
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
                            .child(icon(
                                PhosphorIcon::Trash,
                                15.0,
                                if has_items {
                                    DiscowTheme::color(DiscowTheme::COLOR_DANGER)
                                } else {
                                    DiscowTheme::color(DiscowTheme::TEXT_MUTED)
                                },
                            ))
                            .child(
                                div()
                                    .text_size(DiscowTheme::text_xs())
                                    .font_semibold()
                                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                                    .child("RECYCLE BIN"),
                            ),
                    )
                    .child(
                        div()
                            .font_family(DiscowTheme::FONT_MONO)
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                            .child(items_label),
                    ),
            )
            .child(
                div()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_lg())
                    .font_semibold()
                    .text_color(if has_items {
                        DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
                    } else {
                        DiscowTheme::color(DiscowTheme::TEXT_DIM)
                    })
                    .child(size_label),
            )
            .child(empty_btn)
    }

    fn render_sidebar_drive_item(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let vol = &self.volumes[index];
        let selected = index == self.selected_volume;
        let is_scanning = self.is_volume_scanning(index);
        let drive_letter = vol.root.to_string_lossy();
        let drive_short = drive_letter.trim_end_matches('\\');
        let title = if vol.label.is_empty() {
            drive_short.to_string()
        } else {
            format!("{drive_short} {}", vol.label)
        };

        let segments = self
            .volume_segments(index)
            .unwrap_or_else(|| vol.segments(None));

        let bg = if selected {
            DiscowTheme::color(DiscowTheme::BG_HOVER)
        } else {
            gpui::transparent_black()
        };

        let border_color = if selected {
            DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE)
        } else {
            gpui::transparent_black()
        };

        let icon_color = if selected {
            DiscowTheme::color(DiscowTheme::COLOR_USER)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_MUTED)
        };

        let title_color = if selected {
            DiscowTheme::color(DiscowTheme::TEXT_PRIMARY)
        } else {
            DiscowTheme::color(DiscowTheme::TEXT_MUTED)
        };

        div()
            .id(("sidebar-drive", index))
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .px_3()
            .py_2()
            .rounded(px(6.0))
            .border_1()
            .border_color(border_color)
            .bg(bg)
            .cursor_pointer()
            .hover(|s| {
                if selected {
                    s
                } else {
                    s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER))
                        .border_color(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE))
                }
            })
            .active(|s| {
                s.bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                    .opacity(0.88)
            })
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
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .flex_1()
                            .child(icon(PhosphorIcon::HardDrive, 16.0, icon_color))
                            .child(
                                div()
                                    .text_size(DiscowTheme::text_md())
                                    .font_semibold()
                                    .text_color(title_color)
                                    .whitespace_nowrap()
                                    .overflow_x_hidden()
                                    .child(title),
                            ),
                    )
                    .child(if is_scanning {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0))
                            .px(px(7.0))
                            .py(px(1.5))
                            .rounded(px(999.0))
                            .bg(DiscowTheme::color(DiscowTheme::BG_ACTIVE_ROW))
                            .border_1()
                            .border_color(DiscowTheme::color(DiscowTheme::BORDER_SUBTLE_ACTIVE))
                            .flex_shrink_0()
                            .child(
                                icon(
                                    PhosphorIcon::CircleNotch,
                                    11.0,
                                    DiscowTheme::color(DiscowTheme::COLOR_USER),
                                )
                                .with_timed_transformation(TimedTransformation::rotation(
                                    Duration::from_millis(850),
                                    Transformation::default(),
                                )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_medium()
                                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                                    .child("Scanning"),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                            .flex_shrink_0()
                            .child(vol.fs_type.clone())
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .font_family(DiscowTheme::FONT_MONO)
                            .text_size(DiscowTheme::text_sm())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                            .child(format!("{} free", format_bytes(vol.free_bytes))),
                    )
                    .child(
                        div()
                            .font_family(DiscowTheme::FONT_MONO)
                            .text_size(DiscowTheme::text_xs())
                            .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                            .child(format_bytes(vol.total_bytes)),
                    ),
            )
            .child(render_capacity_bar(vol.total_bytes, segments))
    }
}
