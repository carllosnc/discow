use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px, relative,
};
use gpui_component::StyledExt;

use crate::charts::donut::DonutSlice;
use crate::state::DiscowApp;
use crate::theme::{DiscowTheme, format_bytes};

pub fn render_stacked_bar_chart(
    slices: &[DonutSlice],
    scope_name: &str,
    scope_bytes: u64,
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
        let mut seg = div()
            .id(("stacked-seg", idx))
            .h_full()
            .w(relative(slice.fraction))
            .bg(DiscowTheme::color(slice.color));

        if slice.is_dir
            && let Some(node_id) = slice.node_id
        {
            seg = seg
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .on_click(cx.listener(move |app, _ev, _win, cx| {
                    app.navigate_to(node_id, cx);
                }));
        }

        bar = bar.child(seg);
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
                    .text_xs()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .overflow_x_hidden()
                    .child(slice.label.clone()),
            );

        if slice.is_readonly {
            left = left.child(
                div()
                    .text_xs()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_DIM))
                    .child("🔒"),
            );
        }

        let right = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .flex_shrink_0()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(format_bytes(slice.bytes)),
            )
            .child(
                div()
                    .w(px(44.0))
                    .text_right()
                    .text_xs()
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
                        .text_sm()
                        .font_semibold()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                        .child(scope_name.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                        .child(format_bytes(scope_bytes)),
                ),
        )
        .child(bar)
        .child(legend)
}
