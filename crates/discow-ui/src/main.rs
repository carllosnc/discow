#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod charts;
mod icons;
mod state;
mod theme;
mod views;

use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, WindowBounds,
    WindowOptions, div, px, size,
};

use crate::icons::DiscowAssets;
use crate::state::{ActiveTab, DiscowApp};
use crate::theme::DiscowTheme;

impl Render for DiscowApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gap = px(DiscowTheme::SECTION_GAP);

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .p(gap)
            .gap(gap)
            .font_family(DiscowTheme::FONT_FAMILY)
            .text_size(DiscowTheme::text_sm())
            .bg(DiscowTheme::color(DiscowTheme::BG_SHELL))
            .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
            .child(self.render_top_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .gap(gap)
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .gap(gap)
                            .child(self.render_sub_header(cx))
                            .child(self.render_active_tab(cx)),
                    ),
            )
            .child(self.render_status_bar(cx))
            .child(self.render_confirm_dialog(cx))
    }
}

impl DiscowApp {
    fn render_active_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        match self.active_tab {
            ActiveTab::Overview => self.render_overview(cx).into_any_element(),
            ActiveTab::QuickCleanup => self.render_quick_cleanup(cx).into_any_element(),
            ActiveTab::Explorer => self.render_explorer(cx).into_any_element(),
        }
    }
}

fn main() {
    gpui_platform::application()
        .with_assets(DiscowAssets)
        .run(|cx: &mut App| {
            gpui_component::init(cx);
            cx.text_system()
                .add_fonts(DiscowTheme::embedded_fonts())
                .expect("failed to load bundled Inter fonts");

            let bounds = WindowBounds::centered(None, size(px(1260.0), px(780.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(bounds),
                    ..Default::default()
                },
                |window, cx| {
                    let app = cx.new(DiscowApp::new);
                    cx.new(|cx| gpui_component::Root::new(app, window, cx))
                },
            )
            .expect("failed to open main window");
        });
}
