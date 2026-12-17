//! Cooperative cancellation (and pausing) for a running turn.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

#[derive(Debug, Default)]
struct Inner {
    cancelled: AtomicBool,
    paused: AtomicBool,
    changed: Notify,
}

/// Cheap clonable stop flag, checked between steps. It can also hold a turn
/// between steps while the user takes over (the back desk's peek window).
#[derive(Debug, Clone, Default)]
pub struct CancelFlag(Arc<Inner>);

impl CancelFlag {
    pub fn new() -> Self {
        Self::default()
    }
    /// Ask the turn to stop at the next checkpoint.
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        self.0.changed.notify_waiters();
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }
    /// Clear before starting a new turn.
    pub fn reset(&self) {
        self.0.cancelled.store(false, Ordering::SeqCst);
        self.0.paused.store(false, Ordering::SeqCst);
    }
    /// Hold the turn at its next checkpoint until [`resume`](Self::resume).
    pub fn pause(&self) {
        self.0.paused.store(true, Ordering::SeqCst);
    }
    pub fn resume(&self) {
        self.0.paused.store(false, Ordering::SeqCst);
        self.0.changed.notify_waiters();
    }
    pub fn is_paused(&self) -> bool {
        self.0.paused.load(Ordering::SeqCst)
    }
    /// Wait while paused (cancelling also ends the wait). Returns whether it waited.
    pub async fn wait_while_paused(&self) -> bool {
        let mut waited = false;
        loop {
            let changed = self.0.changed.notified();
            if !self.is_paused() || self.is_cancelled() {
                return waited;
            }
            waited = true;
            changed.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn pause_holds_until_resumed() {
        let f = CancelFlag::new();
        assert!(!f.wait_while_paused().await);
        f.pause();
        let g = f.clone();
        let waiter = tokio::spawn(async move { g.wait_while_paused().await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(!waiter.is_finished());
        f.resume();
        assert!(waiter.await.unwrap());
    }

    #[tokio::test]
    async fn cancel_ends_a_pause() {
        let f = CancelFlag::new();
        f.pause();
        let g = f.clone();
        let waiter = tokio::spawn(async move { g.wait_while_paused().await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        f.cancel();
        assert!(waiter.await.unwrap());
        assert!(f.is_cancelled());
    }
}
