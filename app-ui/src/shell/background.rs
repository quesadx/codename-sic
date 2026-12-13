//! One pattern for a disk read that must not block the UI thread: read in the
//! background, then apply on the UI thread only if the world has not moved on.

use super::*;

impl Shell {
    /// Run `work` off the UI thread, then `apply` its result on it unless
    /// `current` (checked on the UI thread, after the work) says it went stale.
    /// Callers make staleness a generation counter they bump before calling.
    pub(super) fn spawn_guarded<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce() -> T + Send + 'static,
        current: impl FnOnce(&Shell) -> bool + 'static,
        apply: impl FnOnce(&mut Shell, T, &mut Window, &mut Context<Shell>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_spawn(async move { work() }).await;
            let _ = this.update_in(cx, |shell, window, cx| {
                if current(shell) {
                    apply(shell, result, window, cx);
                }
            });
        })
        .detach();
    }
}
