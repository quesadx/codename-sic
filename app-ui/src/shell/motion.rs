//! The app's one motion figure.
//!
//! Every entrance, and the sidebar's reveal or collapse, uses the kit
//! dropdown's 150 ms ease-out: floating surfaces fade in while they settle
//! 0.5 rem from above, the top bar's menu strip slides out from behind its
//! trigger, a notice settles into the bottom corner, a folder's rows drop in,
//! and the sidebar and right panel give and take their width from the content.
//! Transitions are one-shot. Tabs, dialogs and other panes stay instant: the
//! next keystroke matters more than the last click. GPUI renders the settled
//! frame when the platform asks for reduced motion.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

// std's Instant panics on wasm32 (D-0058); web-time is std's on the desktop.
use web_time::Instant;

use gpui_kit::base::animation::ease_out_cubic;
use gpui_kit::{
    Animation, AnimationExt as _, App, Context, ElementId, EntityId, InteractiveElement,
    IntoElement, Pixels, Rems, ScrollEvent, ScrollHandle, Styled, Window, point, px, rems,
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

/// A figure driven by a state machine rather than an element: the tab strip's
/// slots and the split pane. It runs on the executor's clock, so tests step it
/// with the rest of the app's motion, and it eases on the same curve as [`enter`].
#[derive(Clone, Copy, Debug)]
pub(super) enum Tween {
    /// Already done: reduced motion, or a figure that needs no frames.
    Settled,
    /// Started at this instant on the executor's clock.
    From(Instant),
}

impl Tween {
    /// A figure starting now, or settled already under reduced motion.
    pub(super) fn start(cx: &App) -> Self {
        if cx.reduce_motion() {
            Self::Settled
        } else {
            Self::From(cx.background_executor().now())
        }
    }

    /// The eased share done at `now`: 0 at the start, 1 once [`ENTER`] has passed.
    pub(super) fn eased(self, now: Instant) -> f32 {
        match self {
            Self::Settled => 1.,
            Self::From(start) => {
                let t = now.saturating_duration_since(start).as_secs_f32();
                ease_out_cubic(t / ENTER.as_secs_f32())
            }
        }
    }

    /// Whether the figure still changes what is drawn at `now`.
    pub(super) fn running(self, now: Instant) -> bool {
        match self {
            Self::Settled => false,
            Self::From(start) => now.saturating_duration_since(start) < ENTER,
        }
    }
}

/// Asks for one more frame while a figure runs. At most one request is pending,
/// so renders that happen inside a frame do not stack repaints.
#[derive(Default)]
pub(super) struct Repaint(Rc<Cell<bool>>);

impl Repaint {
    /// Repaint `view` on the next frame unless a repaint is already pending.
    pub(super) fn request(&self, view: EntityId, window: &mut Window) {
        if self.0.replace(true) {
            return;
        }
        let pending = self.0.clone();
        window.on_next_frame(move |_, cx| {
            pending.set(false);
            cx.notify(view);
        });
    }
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
/// backdrop layer, which then only fades with its panel. `closing` runs the
/// same curve backwards, rising back out as it fades.
pub(super) fn overlay_enter<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    rest: Rems,
    travel: Rems,
    closing: bool,
) -> impl IntoElement {
    element.with_animation(id, enter(), move |element, delta| {
        let open = if closing { 1.0 - delta } else { delta };
        element
            .opacity(open)
            .top(rems(rest.0 - travel.0 * (1.0 - open)))
    })
}

/// Slide a panel snapped to the left edge in from (or back out past) that edge.
///
/// The parent clips, so the panel is covered by the edge it leaves through, like
/// the sidebar giving its width back. `closing` runs the same curve backwards.
pub(super) fn edge_enter<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    width: Rems,
    closing: bool,
) -> impl IntoElement {
    element.with_animation(id, enter(), move |element, delta| {
        let open = if closing { 1.0 - delta } else { delta };
        element.left(rems(-width.0 * (1.0 - open)))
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
    smooth_wheel_when(element, handle, on, |_| true)
}

/// [`smooth_wheel`] for a surface that owns some wheel events itself, such as
/// the PDF viewer's Ctrl/Cmd+wheel zoom.
pub(super) fn smooth_wheel_when<E: InteractiveElement>(
    element: E,
    handle: &ScrollHandle,
    on: bool,
    accepts: impl Fn(&ScrollEvent) -> bool + 'static,
) -> E {
    if !on {
        return element;
    }
    let handle = handle.clone();
    element.on_scroll(move |event: &ScrollEvent, window, cx| {
        if !accepts(event) || event.delta.precise() || cx.reduce_motion() {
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

/// Time constant of a surface that eases after its target: 95 % of the gap in
/// [`ENTER`], so it reads like the app's other scrolling.
const FOLLOW_TAU: f32 = 0.05;

/// One frame of a follow: given the share of the gap to close, it returns
/// whether another frame is needed.
pub(super) type FollowTick = Rc<dyn Fn(f32, &mut App) -> bool>;

/// Run `tick` once a frame until it returns false. The share it gets comes from
/// the elapsed time, so a slow frame closes more of the gap and the motion keeps
/// its pace instead of slowing down. A long stall is capped at 100 ms.
pub(super) fn follow(window: &mut Window, tick: FollowTick) {
    // web_time's Instant: std's on the desktop, a JS clock on wasm (D-0058).
    #[allow(clippy::disallowed_methods)]
    let last = Instant::now();
    follow_frame(window, last, tick);
}

fn follow_frame(window: &mut Window, last: Instant, tick: FollowTick) {
    window.on_next_frame(move |window, cx| {
        #[allow(clippy::disallowed_methods)]
        let now = Instant::now();
        let elapsed = now.duration_since(last).as_secs_f32().min(0.1);
        if tick(1.0 - (-elapsed / FOLLOW_TAU).exp(), cx) {
            follow_frame(window, now, tick);
        }
    });
}

/// The pace of an ambient figure, one that has no end: 20 frames a second, a timer and not
/// the display's frame rate, so a high-refresh screen does not make the app work harder
/// for the same picture. A slow sway reads as smooth at that pace, and every frame is a
/// whole window's repaint.
pub(super) const AMBIENT_FRAME: Duration = Duration::from_millis(50);

/// Keeps an ambient figure (the Garden's wind) alive while its surface is rendered: each
/// render that finds the figure moving asks for one more repaint a frame later. At most one
/// request is pending, and a surface that stops being rendered (another tab, a hidden
/// window) stops asking, so the loop ends by itself and a still figure never wakes the app.
#[derive(Default)]
pub(super) struct Ambient(Rc<Cell<bool>>);

impl Ambient {
    pub(super) fn request<T: 'static>(&self, cx: &mut Context<T>) {
        if self.0.replace(true) {
            return;
        }
        let pending = self.0.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AMBIENT_FRAME).await;
            pending.set(false);
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// Whether a repaint is waiting on its timer.
    #[cfg(test)]
    pub(super) fn pending(&self) -> bool {
        self.0.get()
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
