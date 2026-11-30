#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod charts;
mod state;
mod theme;
mod views;

use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, WindowBounds,
    WindowOptions, div, px, size,
};
use gpui_component::StyledExt;

use crate::state::{ActiveTab, DiscowApp, ScanState};
use crate::theme::{DiscowTheme, format_bytes};

impl Render for DiscowApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(DiscowTheme::color(DiscowTheme::BG_CANVAS))
            .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
            .child(self.render_header(cx))
            .child(self.render_active_tab(cx))
            .child(self.render_status_bar(cx))
    }
}

impl DiscowApp {
    fn render_active_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        match self.active_tab {
            ActiveTab::Overview => self.render_overview(cx).into_any_element(),
            ActiveTab::QuickCleanup | ActiveTab::Explorer => {
                self.render_body_placeholder(cx).into_any_element()
            }
        }
    }

    fn render_body_placeholder(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let tab_title = match self.active_tab {
            ActiveTab::Overview => "Overview",
            ActiveTab::QuickCleanup => "Quick Cleanup",
            ActiveTab::Explorer => "Explorer",
        };

        let detail = match &self.scan_state {
            ScanState::Scanning(progress) => format!(
                "Scanning {} files ({})...",
                progress.files_scanned,
                format_bytes(progress.bytes_scanned)
            ),
            ScanState::Error(err) => format!("Scan failed: {err}"),
            ScanState::Idle => {
                if let Some(tree) = &self.tree {
                    let node = tree.node(self.current_node);
                    format!(
                        "{} — {} ({} files)",
                        node.name,
                        format_bytes(node.size),
                        node.file_count
                    )
                } else {
                    "Click Scan Drive or Scan Folder... to analyze disk usage.".to_string()
                }
            }
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_PRIMARY))
                    .child(tab_title),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(DiscowTheme::color(DiscowTheme::TEXT_MUTED))
                    .child(detail),
            )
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
