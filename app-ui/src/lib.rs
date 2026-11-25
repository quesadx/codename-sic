//! GPUI shell for sic.
//!
//! This is the only crate allowed to depend on GPUI. See D-0003 and M0-002.

use gpui_kit::{
    App, Bounds, Context, FocusHandle, KeyDownEvent, Render, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size, white,
};

pub struct SmokeView {
    focus: FocusHandle,
    last_key: String,
}

impl SmokeView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            last_key: "press any key".to_string(),
        }
    }
}

impl Render for SmokeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(rgb(0x111111))
            .text_color(white())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                this.last_key = format!("last key: {}", event.keystroke.key);
                cx.notify();
            }))
            .child(div().text_3xl().child("sic"))
            .child(div().text_sm().child("GPUI smoke test"))
            .child(div().text_lg().child(self.last_key.clone()))
    }
}

pub fn run() {
    gpui_kit::application().run(|cx: &mut App| {
        gpui_kit::init(cx);

        let bounds = Bounds::centered(None, size(px(720.), px(480.)), cx);
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("sic".into()),
                    ..Default::default()
                }),
                app_id: Some("sic".into()),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| SmokeView::new(window, cx)),
        )
        .expect("failed to open the sic smoke window");

        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn typing_updates_the_last_key(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);

        let (handle, view) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| SmokeView::new(window, cx))
            })
            .expect("open test window")
        });

        cx.update_window(handle, |_, window, cx| {
            window.press("a", cx);
        })
        .expect("dispatch key");

        let last_key = cx.update(|cx| view.read(cx).last_key.clone());
        assert_eq!(last_key, "last key: a");
    }
}
