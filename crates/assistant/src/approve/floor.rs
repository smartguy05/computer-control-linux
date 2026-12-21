//! Who has the microphone, and whether a spoken question is being asked. One
//! `MicHub` feeds both the hands-free loop (`voice/listen.rs`) and a spoken
//! approval. [`Floor`] keeps three things, shared by the
//! [`VoiceConfirmer`](super::VoiceConfirmer), the voice and the session's
//! interceptor:
//!
//! - **Asking** ([`Floor::asking`]): a question is in progress, from waiting
//!   for the speech queue through its answer. The interceptor holds back
//!   anything submitted meanwhile (so "yes" is never also a request), except a
//!   stop ("stop", "cancel"), which stops the turn the Stop key's way.
//! - **Open** ([`Floor::open`]): the question is listening for its answer (the
//!   waiting tone and the window). Only then does the hands-free loop yield:
//!   it resets its wake detector and takes no follow-up. While the question
//!   (or a narration before it) plays, the floor is not open, so the wake word
//!   still interrupts the assistant as always; a "Juniper, stop" then reaches
//!   the interceptor while the question is still asking, and stops the turn.
//!   During the window a wake word + "stop" is an answer the question hears
//!   itself (`interpret` gives Stop).
//! - **Stops** ([`Floor::stop`]): the Stop key (`Voice::stop`) ends any
//!   question being asked or waiting its turn, at once.
//! - **The turn** ([`Floor::turn`]): held from a spoken question to its
//!   answer, by approvals and problem reports alike. Every `MicHub` subscriber
//!   hears the same audio, so one "yes" would answer every question listening.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::watch;

/// Shared between the [`VoiceConfirmer`](super::VoiceConfirmer), the voice and
/// the session interceptor. Cheap to clone; clones share the state.
#[derive(Debug, Clone)]
pub struct Floor(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    asking: AtomicUsize,
    open: AtomicUsize,
    /// Bumped by every [`Floor::stop`].
    stops: watch::Sender<u64>,
    /// Held by the one spoken question asked now.
    turn: Arc<tokio::sync::Mutex<()>>,
}

impl Default for Floor {
    fn default() -> Self {
        Self(Arc::new(Inner {
            asking: AtomicUsize::new(0),
            open: AtomicUsize::new(0),
            stops: watch::channel(0).0,
            turn: Arc::default(),
        }))
    }
}

/// The floor is held open (listening) while this lives.
#[derive(Debug)]
pub struct Open(Floor);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.0.open.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A question is being asked while this lives.
#[derive(Debug)]
pub struct Asking(Floor);

impl Drop for Asking {
    fn drop(&mut self) {
        self.0.0.asking.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Resolves at the next [`Floor::stop`] after it was made.
pub struct Stops(watch::Receiver<u64>);

impl Stops {
    /// Wait for the Stop key.
    pub async fn stopped(&mut self) {
        if self.0.changed().await.is_err() {
            // The floor is gone: nothing can stop the question any more.
            std::future::pending::<()>().await;
        }
    }
}

impl Floor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Open the floor (listening) until the returned guard is dropped (also
    /// when the question's future is dropped because the card answered first).
    pub fn open(&self) -> Open {
        self.0.open.fetch_add(1, Ordering::SeqCst);
        Open(self.clone())
    }

    /// Whether a spoken question is listening for its answer now.
    pub fn is_open(&self) -> bool {
        self.0.open.load(Ordering::SeqCst) > 0
    }

    /// Mark a question as being asked until the returned guard is dropped.
    pub fn asking(&self) -> Asking {
        self.0.asking.fetch_add(1, Ordering::SeqCst);
        Asking(self.clone())
    }

    /// Whether a spoken question is being asked (or listening) now.
    pub fn is_asking(&self) -> bool {
        self.0.asking.load(Ordering::SeqCst) > 0 || self.is_open()
    }

    /// Wait for the turn to ask aloud; others wait while the guard lives.
    pub async fn turn(&self) -> tokio::sync::OwnedMutexGuard<()> {
        self.0.turn.clone().lock_owned().await
    }

    /// The Stop key: end every question being asked or waiting its turn.
    pub fn stop(&self) {
        self.0.stops.send_modify(|n| *n = n.wrapping_add(1));
    }

    /// Told of every [`stop`](Self::stop) from now on.
    pub fn stops(&self) -> Stops {
        Stops(self.0.stops.subscribe())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_floor_is_open_while_any_question_listens() {
        let floor = Floor::new();
        assert!(!floor.is_open());
        let first = floor.open();
        let shared = floor.clone();
        assert!(shared.is_open(), "clones share the state");
        let second = shared.open();
        drop(first);
        assert!(floor.is_open(), "another question is still open");
        drop(second);
        assert!(!floor.is_open());
    }

    #[test]
    fn asking_is_not_listening() {
        let floor = Floor::new();
        let asking = floor.asking();
        assert!(floor.is_asking());
        assert!(
            !floor.is_open(),
            "the wake word still works while it speaks"
        );
        let open = floor.open();
        assert!(floor.is_open() && floor.is_asking());
        drop(asking);
        assert!(floor.is_asking(), "listening counts as asking");
        drop(open);
        assert!(!floor.is_asking());
    }

    #[tokio::test]
    async fn a_dropped_question_closes_the_floor() {
        let floor = Floor::new();
        let f = floor.clone();
        let asking = tokio::spawn(async move {
            let _asking = f.asking();
            let _open = f.open();
            std::future::pending::<()>().await;
        });
        while !floor.is_open() {
            tokio::task::yield_now().await;
        }
        asking.abort();
        let _ = asking.await;
        assert!(
            !floor.is_open() && !floor.is_asking(),
            "an aborted question must not keep the microphone"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn stop_wakes_only_those_watching_before_it() {
        let floor = Floor::new();
        floor.stop();
        let mut stops = floor.stops();
        let early = tokio::time::timeout(Duration::from_secs(1), stops.stopped()).await;
        assert!(early.is_err(), "an earlier stop does not count");
        let f = floor.clone();
        let waiting = tokio::spawn(async move { stops.stopped().await });
        tokio::task::yield_now().await;
        f.stop();
        tokio::time::timeout(Duration::from_secs(1), waiting)
            .await
            .expect("the stop is seen")
            .unwrap();
    }
}
