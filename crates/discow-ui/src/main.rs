#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod charts;
mod state;
mod theme;
mod views;

use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, WindowBounds,
    WindowOptions, div, px, size,
};

use crate::state::{ActiveTab, DiscowApp};
use crate::theme::DiscowTheme;

impl Render for DiscowApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
            .child(self.render_header(cx))
            .child(self.render_active_tab(cx))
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
    gpui_platform::application().run(|cx: &mut App| {
        gpui_component::init(cx);

        let bounds = WindowBounds::centered(None, size(px(1180.0), px(760.0)), cx);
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
