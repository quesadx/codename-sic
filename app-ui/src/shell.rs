//! The application shell: sidebar, content pane and status bar.
//!
//! Vault and note state arrive with M2-002; this view only establishes the
//! regions and their empty states.

use gpui_kit::component::{ActiveTheme, status_bar::StatusBar};
use gpui_kit::{
    App, Context, IntoElement, ParentElement, Render, Role, Styled, TestSupportExt, Window, div,
    prelude::*, px,
};

pub struct Shell;

impl Shell {
    pub fn new() -> Self {
        Self
    }

    fn sidebar(cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id("sidebar")
            .test_support()
            .w(px(240.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_2()
            .border_r_1()
            .border_color(theme.sidebar_border)
            .bg(theme.sidebar)
            .p_4()
            .child(
                div()
                    .text_lg()
                    .text_color(theme.sidebar_foreground)
                    .child("sic"),
            )
            .child(
                div()
                    .id("sidebar-empty")
                    .aria_label("No vault open")
                    .test_support()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("No vault open"),
            )
    }

    fn content(cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id("content")
            .aria_label("Open a vault to begin")
            .test_support()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.background)
            .text_color(theme.muted_foreground)
            .child("Open a vault to begin")
    }

    fn status_bar() -> impl IntoElement {
        let version = format!("sic {}", env!("CARGO_PKG_VERSION"));
        div()
            .id("status")
            .role(Role::Status)
            .aria_label(version.clone())
            .test_support()
            .child(StatusBar::new().left("No vault open").right(version))
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(Self::sidebar(cx))
                    .child(Self::content(cx)),
            )
            .child(Self::status_bar())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::component::{Theme, ThemeMode};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{Bounds, Point, TestAppContext, WindowBounds, WindowOptions, size};

    #[gpui_kit::test]
    fn theme_is_dark_with_the_single_accent(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::init(cx);

            let theme = Theme::global(cx);
            assert_eq!(theme.mode, ThemeMode::Dark);
            assert_eq!(
                theme.colors.accent,
                gpui_kit::rgb(crate::theme::ACCENT).into()
            );
            assert_eq!(theme.colors.primary, theme.colors.accent);
        });
    }

    #[gpui_kit::test]
    fn shell_renders_its_regions_and_empty_state(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(800.), px(600.)),
            })),
            ..Default::default()
        };
        let (handle, _) = cx.update(|cx| {
            gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Shell::new()))
                .expect("open test window")
        });

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("sidebar-empty").label(), Some("No vault open"));
            assert_eq!(
                window.find("content").label(),
                Some("Open a vault to begin")
            );
            let version = format!("sic {}", env!("CARGO_PKG_VERSION"));
            assert_eq!(window.find("status").label(), Some(version.as_str()));
            assert!(window.find("sidebar").bounds().size.width > px(0.));
        })
        .expect("render shell");
    }
}
