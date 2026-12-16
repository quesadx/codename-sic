//! Shared window chrome for client-decorated Linux windows.

use gpui_kit::base::TextSelection;
use gpui_kit::component::{ActiveTheme as _, GlobalState, Icon, IconName};
use gpui_kit::{
    AnyElement, App, ClickEvent, Decorations, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Role, Styled, TestSupportExt, Window, div, prelude::*, rems,
};

use crate::scale;

/// Whether this window should draw the app's window bar: the compositor granted
/// client-side decorations, or `KSIC_WINDOW_BAR=1` (`run-with-toolbar`) forces it.
pub(crate) fn shows_window_bar(window: &Window) -> bool {
    window_bar_forced(std::env::var_os("KSIC_WINDOW_BAR").as_deref())
        || matches!(window.window_decorations(), Decorations::Client { .. })
}

fn window_bar_forced(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|value| value == "1" || value == "always")
}

/// A press on the bar starts a window move; a double click zooms it. Controls in
/// the bar prevent the default, so their own clicks never reach this.
pub(crate) fn drag_mouse_down(
    should_move: &mut bool,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    if !shows_window_bar(window) {
        *should_move = false;
        return;
    }
    if event.click_count == 2 && !window.default_prevented() {
        *should_move = false;
        window.zoom_window();
        return;
    }
    *should_move = !window.default_prevented();
    if *should_move {
        GlobalState::suppress_text_selection(cx);
    }
}

pub(crate) fn drag_mouse_move(
    should_move: &mut bool,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut App,
) {
    if event.pressed_button != Some(MouseButton::Left) {
        *should_move = false;
        return;
    }
    if *should_move {
        *should_move = false;
        TextSelection::end(window, cx);
        cx.stop_active_drag(window);
        window.start_window_move();
    }
}

/// The trailing window-control group, or `None` when the platform draws server-side
/// decorations and the bar is not forced.
pub(crate) fn window_controls(
    window: &Window,
    cx: &mut App,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Option<AnyElement> {
    if !shows_window_bar(window) {
        return None;
    }
    let theme = cx.theme();
    let border = theme.sidebar_border;
    let muted = theme.muted_foreground;
    let foreground = theme.foreground;
    let hover = theme.list_hover;
    let active = theme.list_active;
    let capabilities = window.window_controls();
    let cell = move |id: &'static str, label: &'static str, icon: IconName| {
        div()
            .id(id)
            .role(Role::Button)
            .test_support()
            .aria_label(label)
            .flex()
            .items_center()
            .justify_center()
            .h_full()
            .w(rems(scale::BAR))
            .flex_shrink_0()
            .cursor_pointer()
            .text_color(muted)
            .hover(move |style| style.bg(hover).text_color(foreground))
            .active(move |style| style.bg(active).text_color(foreground))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(Icon::new(icon).size(rems(scale::ICON)))
    };
    let mut group = div()
        .id("window-controls")
        .test_support()
        .flex()
        .items_center()
        .h_full()
        .flex_shrink_0()
        .border_l_1()
        .border_color(border);
    if capabilities.minimize {
        group = group.child(
            cell(
                "window-minimize",
                "Minimize window",
                IconName::WindowMinimize,
            )
            .on_click(|_, window, _| window.minimize_window()),
        );
    }
    if capabilities.maximize {
        let maximized = window.is_maximized();
        let icon = if maximized {
            IconName::WindowRestore
        } else {
            IconName::WindowMaximize
        };
        let label = if maximized {
            "Restore window"
        } else {
            "Maximize window"
        };
        group = group.child(
            cell("window-maximize", label, icon).on_click(|_, window, _| window.zoom_window()),
        );
    }
    group =
        group.child(cell("window-close", "Close window", IconName::WindowClose).on_click(on_close));
    Some(group.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_bar_force_accepts_one_or_always() {
        assert!(window_bar_forced(Some(std::ffi::OsStr::new("1"))));
        assert!(window_bar_forced(Some(std::ffi::OsStr::new("always"))));
        assert!(!window_bar_forced(None));
        assert!(!window_bar_forced(Some(std::ffi::OsStr::new("0"))));
        assert!(!window_bar_forced(Some(std::ffi::OsStr::new(""))));
    }
}
