use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, ease_out_quint, px, relative,
};
use gpui_component::StyledExt;

use crate::charts::donut::DonutSlice;
use crate::icons::{PhosphorIcon, icon};
use crate::state::DiscowApp;
use crate::theme::{DiscowTheme, format_bytes};

pub fn render_stacked_bar_chart(
    slices: &[DonutSlice],
    scope_name: &str,
    scope_bytes: u64,
    results_anim_id: u64,
    cx: &mut Context<DiscowApp>,
) -> impl IntoElement {
    let mut bar = div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(28.0))
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(DiscowTheme::color(DiscowTheme::BORDER_HAIRLINE));

    for (idx, slice) in slices.iter().enumerate() {
        let fraction = slice.fraction;
        let mut seg = div()
            .id(("stacked-seg", idx))
            .h_full()
            .bg(DiscowTheme::color(slice.color));

        if slice.is_dir
            && let Some(node_id) = slice.node_id
        {
            seg = seg
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .active(|s| s.opacity(0.7))
                .on_click(cx.listener(move |app, _ev, _win, cx| {
                    app.navigate_to(node_id, cx);
                }));
        }

        let animated_seg = seg.with_animation(
            SharedString::from(format!("stacked-seg-fill-{idx}-{results_anim_id}")),
            Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
            move |el, delta| el.w(relative((fraction * delta).clamp(0.0, 1.0))),
        );

        bar = bar.child(animated_seg);
    }

    let mut legend = div().flex().flex_col().w_full().gap_1();

    for (idx, slice) in slices.iter().enumerate() {
        let pct = format!("{:.1}%", slice.fraction * 100.0);
        let mut row = div()
            .id(("stacked-legend", idx))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .px_2()
            .py_1()
            .rounded(px(3.0))
            .hover(|s| s.bg(DiscowTheme::color(DiscowTheme::BG_HOVER)));

        if slice.is_dir
            && let Some(node_id) = slice.node_id
        {
            row = row
                .cursor_pointer()
                .on_click(cx.listener(move |app, _ev, _win, cx| {
                    app.navigate_to(node_id, cx);
                }));
        }

        let mut left = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .min_w_0()
            .flex_1()
            .child(
                div()
                    .w(px(10.0))
                    .h(px(10.0))
                    .rounded(px(2.0))
                    .flex_shrink_0()
                    .bg(DiscowTheme::color(slice.color)),
            )
            .child(
                div()
                    .text_size(DiscowTheme::text_sm())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .overflow_x_hidden()
                    .child(slice.label.clone()),
            );

        if slice.is_readonly {
            left = left.child(icon(
                PhosphorIcon::LockSimple,
                13.0,
                DiscowTheme::color(DiscowTheme::TEXT_DIM),
            ));
        }

        let right = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .flex_shrink_0()
            .child(
                div()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_sm())
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(format_bytes(slice.bytes)),
            )
            .child(
                div()
                    .w(px(52.0))
                    .text_right()
                    .font_family(DiscowTheme::FONT_MONO)
                    .text_size(DiscowTheme::text_xs())
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(pct),
            );

        legend = legend.child(row.child(left).child(right));
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_1()
        .gap_4()
        .pt_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .justify_between()
                .child(
                    div()
                        .text_size(DiscowTheme::text_md())
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .child(scope_name.to_string()),
                )
                .child(
                    div()
                        .font_family(DiscowTheme::FONT_MONO)
                        .text_size(DiscowTheme::text_sm())
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .child(format_bytes(scope_bytes)),
                ),
        )
        .child(bar)
        .child(legend)
}
