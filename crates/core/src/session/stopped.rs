//! A Stop inside a step: whatever the turn waits for then (the pause before an
//! input, a tool) is let go at once, and nothing after it happens.

use super::turn::Turn;
use crate::error::{CoreError, Result};
use std::future::Future;

impl Turn<'_> {
    /// `work`'s result, or [`CoreError::Cancelled`] the moment the turn is
    /// stopped (`work` is dropped, or never begun when it already was).
    pub(super) async fn unless_stopped<T>(&self, work: impl Future<Output = T>) -> Result<T> {
        let done = tokio::select! {
            biased;
            () = self.cancel.cancelled() => return Err(CoreError::Cancelled),
            done = work => done,
        };
        self.check_stopped()?;
        Ok(done)
    }

    /// [`CoreError::Cancelled`] when the turn was stopped.
    pub(super) fn check_stopped(&self) -> Result<()> {
        if self.cancel.is_cancelled() {
            return Err(CoreError::Cancelled);
        }
        Ok(())
    }
}
