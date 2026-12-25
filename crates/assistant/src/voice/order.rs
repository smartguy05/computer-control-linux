//! Lines in an order that makes sense when two tasks say them: "Okay, I
//! stopped that." from the request he just made, and what the event fan-out
//! still has to say of the same work. Whoever says one decides whether it
//! still holds and hands it to the voice under one lock ([`Voice::deciding`]),
//! and hands it over before going on ([`begin`]): lines are heard in the
//! order they were handed over.

use super::Voice;
use super::speak::Started;
use std::future::Future;
use std::sync::atomic::Ordering;
use std::sync::{Arc, MutexGuard};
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

/// The voice as it was when a line was decided on: a Stop (or whatever else
/// cuts the voice off) since then silences what is said with it, also what was
/// not handed over yet.
pub(crate) struct Now {
    voice: Arc<Voice>,
    /// `Voice::speech` then.
    generation: u64,
}

impl Now {
    /// [`Voice::speak`].
    pub async fn speak(&self, text: &str) {
        self.say(text, true, None).await;
    }

    /// [`Voice::finish`].
    pub async fn finish(&self, reply: &str) {
        self.voice.finish_at(reply, self.generation).await;
    }

    /// [`Voice::narrate`].
    pub async fn narrate(&self, text: &str) {
        self.narrate_cued(text, None).await;
    }

    /// [`narrate`](Self::narrate), sending on `started` at the line's first
    /// audio (dropped unsent if it never plays).
    pub async fn narrate_cued(&self, text: &str, started: Option<Started>) {
        if self.voice.cfg.voice.narrate {
            self.say(text, false, started).await;
        }
    }

    /// Announce an on-screen step ("Clicking Reply.", `voice.narrate_steps`):
    /// the same queue as replies, no follow-up window. `started` is sent at
    /// its first audio, so the step can wait for it (`narrate::cue`).
    pub async fn announce(&self, text: &str, started: Option<Started>) {
        self.say(text, false, started).await;
    }

    /// More of the reply being written ([`Voice::reply_delta`]).
    pub fn reply_delta(&self, text: &str) {
        self.voice.reply_delta(text, self.generation);
    }

    async fn say(&self, text: &str, follow_up: bool, started: Option<Started>) {
        let generation = self.generation;
        self.voice
            .say_at(text, follow_up, started, generation)
            .await;
    }
}

impl Voice {
    /// The voice as it is now.
    pub(crate) fn now(self: &Arc<Self>) -> Now {
        Now {
            voice: self.clone(),
            generation: self.speech.load(Ordering::SeqCst),
        }
    }

    /// The voice as it is now, unless he stopped since there were `stops`
    /// Stops. A Stop counts first and then silences: read the other way
    /// round here, one that comes in between still silences the line.
    pub(crate) fn unless_stopped_since(self: &Arc<Self>, stops: u64) -> Option<Now> {
        let now = self.now();
        (self.stops() == stops).then_some(now)
    }

    /// Held while deciding on a line about work that may be stopped, until it
    /// is handed over ([`begin`]). Never across an await, and never around
    /// [`Voice::stop`]: that waits for a submission, which may wait for this.
    pub(crate) fn deciding(&self) -> MutexGuard<'_, ()> {
        self.order.lock().unwrap_or_else(|e| e.into_inner())
    }
}
