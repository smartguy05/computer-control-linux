//! Lines in an order that makes sense when two tasks say them: "Okay, I
//! stopped that." from the request he just made, and what the event fan-out
//! still has to say of the same work. Whoever says one decides whether it
//! still holds and hands it to the voice under one lock ([`Voice::deciding`]),
//! and hands it over before going on ([`begin`]): lines are heard in the
//! order they were handed over.

use super::Voice;
use std::future::Future;
use std::sync::MutexGuard;
use std::task::{Context, Poll, Waker};

/// Start saying `line` (a future of one of the voice's lines): it has its
/// place in the voice's queue when this returns, and goes on in a task of its
/// own. A line spawned whole could be overtaken by a later one.
pub(crate) fn begin(line: impl Future<Output = ()> + Send + 'static) {
    let mut line = Box::pin(line);
    let first = line.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    if first == Poll::Pending {
        tokio::spawn(line);
    }
}

impl Voice {
    /// Held while deciding on a line about work that may be stopped, until it
    /// is handed over ([`begin`]). Never across an await, and never around
    /// [`Voice::stop`]: that waits for a submission, which may wait for this.
    pub(crate) fn deciding(&self) -> MutexGuard<'_, ()> {
        self.order.lock().unwrap_or_else(|e| e.into_inner())
    }
}
