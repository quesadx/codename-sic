//! A wake-up from a worker thread to a foreground task, with no poll timer.
//!
//! The vault watcher used to set a flag that the shell checked every 250 ms, which
//! woke the timer thread, a worker and the UI thread four times a second on an idle
//! window. Here the foreground task sleeps until the worker sends (docs/PERFORMANCE.md,
//! Run 14).

use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

#[derive(Default)]
struct State {
    set: bool,
    closed: bool,
    waker: Option<Waker>,
}

#[derive(Default)]
struct Shared(Mutex<State>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Update the state, then wake the waiting task outside the lock.
    fn update(&self, change: impl FnOnce(&mut State)) {
        let waker = {
            let mut state = self.lock();
            change(&mut state);
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// The worker half. Dropping it closes the channel.
pub(crate) struct Sender(Arc<Shared>);

/// The foreground half.
pub(crate) struct Receiver(Arc<Shared>);

pub(crate) fn channel() -> (Sender, Receiver) {
    let shared = Arc::new(Shared::default());
    (Sender(shared.clone()), Receiver(shared))
}

impl Sender {
    /// Wake the receiver. Sends made before it next waits count once.
    pub(crate) fn send(&self) {
        self.0.update(|state| state.set = true);
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        self.0.update(|state| state.closed = true);
    }
}

impl Receiver {
    /// Wait for a send: `true` for one, `false` once the sender is gone and none is
    /// pending.
    pub(crate) async fn recv(&self) -> bool {
        poll_fn(|cx| {
            let mut state = self.0.lock();
            if std::mem::take(&mut state.set) {
                Poll::Ready(true)
            } else if state.closed {
                Poll::Ready(false)
            } else {
                state.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        })
        .await
    }

    /// Forget sends that arrived while the caller was busy, so a burst runs it once.
    pub(crate) fn clear(&self) {
        self.0.lock().set = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Wake};

    struct Counter(AtomicUsize);

    impl Wake for Counter {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_send_wakes_a_waiting_receiver_once_and_close_ends_it() {
        let counter = Arc::new(Counter(AtomicUsize::new(0)));
        let waker = Waker::from(counter.clone());
        let mut cx = Context::from_waker(&waker);
        let (tx, rx) = channel();

        let mut idle = pin!(rx.recv());
        assert_eq!(idle.as_mut().poll(&mut cx), Poll::Pending);
        tx.send();
        tx.send();
        assert_eq!(
            counter.0.load(Ordering::SeqCst),
            1,
            "the second send has no one to wake"
        );
        assert_eq!(idle.as_mut().poll(&mut cx), Poll::Ready(true));

        // Two sends before a wait collapse into one.
        tx.send();
        tx.send();
        assert_eq!(pin!(rx.recv()).poll(&mut cx), Poll::Ready(true));
        assert_eq!(pin!(rx.recv()).poll(&mut cx), Poll::Pending);

        // `clear` drops what arrived while the caller was busy.
        tx.send();
        rx.clear();
        assert_eq!(pin!(rx.recv()).poll(&mut cx), Poll::Pending);

        // A pending send is delivered before the close is seen.
        tx.send();
        drop(tx);
        assert_eq!(pin!(rx.recv()).poll(&mut cx), Poll::Ready(true));
        assert_eq!(pin!(rx.recv()).poll(&mut cx), Poll::Ready(false));
    }
}
