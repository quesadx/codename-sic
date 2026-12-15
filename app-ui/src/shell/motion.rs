//! The app's one motion figure.
//!
//! Every entrance, and the sidebar's reveal or collapse, uses the kit
//! dropdown's 150 ms ease-out: floating surfaces fade in while they settle
//! 0.5 rem from above, the top bar's menu strip slides out from behind its
//! trigger, a notice settles into the bottom corner, a folder's rows drop in,
//! and the sidebar gives its width to the content. Transitions are one-shot.
//! Panes, tabs and dialogs stay instant: the next keystroke matters more than
//! the last click. GPUI renders the settled frame when the platform asks for
//! reduced motion.

use std::time::Duration;

// std's Instant panics on wasm32 (D-0058); web-time is std's on the desktop.
use web_time::Instant;

use gpui_kit::base::animation::ease_out_cubic;
use gpui_kit::{
    Animation, AnimationExt as _, ElementId, InteractiveElement, IntoElement, Pixels, Rems,
    ScrollEvent, ScrollHandle, Styled, Window, point, px, rems,
};

/// The app's one entrance timing: the kit's dropdown duration, long enough to
/// read as motion and short enough that a keystroke never waits for it.
pub(super) const ENTER: Duration = Duration::from_millis(150);

/// The distance a settling entrance travels from above.
pub(super) const SETTLE_REMS: f32 = 0.5;

/// The one entrance animation, so no surface picks its own speed or curve.
pub(super) fn enter() -> Animation {
    Animation::new(ENTER).with_easing(ease_out_cubic)
}

/// Open or close a horizontal panel by its width, on the one figure.
///
/// `closing` runs the same curve backwards, so the panel hands its width back
/// to the content at the speed it took it.
pub(super) fn width_enter<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    width: Rems,
    closing: bool,
) -> impl IntoElement {
    element.with_animation(id, enter(), move |element, delta| {
        let open = if closing { 1.0 - delta } else { delta };
        element.w(rems(width.0 * open))
    })
}

/// Fade an overlay in while it settles down from `travel` above `rest`.
///
/// `rest` is the top inset the surface lays out at: the absolute offset of a
/// top-bar menu, or zero for a `relative()` panel. Pass zero for both on a
/// backdrop layer, which then only fades with its panel.
pub(super) fn overlay_enter<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    rest: Rems,
    travel: Rems,
) -> impl IntoElement {
    element.with_animation(id, enter(), move |element, delta| {
        element
            .opacity(delta)
            .top(rems(rest.0 - travel.0 * (1.0 - delta)))
    })
}

/// Glide a mouse wheel's line steps on the one figure instead of jumping.
///
/// GPUI's own listener on the same element has already moved `handle` by the
/// step; this one takes it back and replays it over [`ENTER`]. Each step glides
/// on its own and they add up, so a fast wheel needs no shared target. Touchpad
/// pixel deltas are already smooth and pass through, as does reduced motion.
pub(super) fn smooth_wheel<E: InteractiveElement>(
    element: E,
    handle: &ScrollHandle,
    on: bool,
) -> E {
    if !on {
        return element;
    }
    let handle = handle.clone();
    element.on_scroll(move |event: &ScrollEvent, window, cx| {
        if event.delta.precise() || cx.reduce_motion() {
            return;
        }
        let step = event.delta.pixel_delta(window.line_height()).y;
        if step == px(0.) {
            return;
        }
        let offset = handle.offset();
        handle.set_offset(point(offset.x, offset.y - step));
        // web_time's Instant: std's on the desktop, a JS clock on wasm (D-0058).
        #[allow(clippy::disallowed_methods)]
        glide(handle.clone(), step, Instant::now(), px(0.), window);
    })
}

/// One frame of a wheel step: apply the eased share not yet applied. Layout
/// clamps the offset, so a step past either end just stops there.
fn glide(handle: ScrollHandle, step: Pixels, start: Instant, applied: Pixels, window: &mut Window) {
    let t = (start.elapsed().as_secs_f32() / ENTER.as_secs_f32()).min(1.0);
    let target = step * ease_out_cubic(t);
    let offset = handle.offset();
    handle.set_offset(point(offset.x, offset.y + (target - applied)));
    // A refresh repaints cached views too, such as the editor's rows.
    window.refresh();
    if t < 1.0 {
        window.on_next_frame(move |window, _| glide(handle, step, start, target, window));
    }
}

/// Drop a row's content into its row on the one figure.
///
/// The row's slot and fill are laid out before it appears, so only the label
/// travels: the row's own clip keeps an entering row from painting over the
/// folder row it drops from. Opacity stays at one, so the opened folder never
/// flashes an empty gap while the rows settle.
pub(super) fn row_enter<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
) -> impl IntoElement {
    element.with_animation(id, enter(), |element, delta| {
        element.top(rems(-SETTLE_REMS * (1.0 - delta)))
    })
}
