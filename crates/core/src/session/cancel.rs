//! Cooperative cancellation (and pausing) for a running turn.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

#[derive(Debug, Default)]
struct Inner {
    cancelled: AtomicBool,
    paused: AtomicBool,
    /// Paused since the turn last noticed ([`CancelFlag::wait_while_paused`]).
    taken_over: AtomicBool,
    /// Another assistant used the same desktop during this turn.
    shared: AtomicBool,
    changed: Notify,
    /// Whether a turn is running under this flag, and what the user said while
    /// it ran (for its next step). One lock, so a note never lands between turns.
    notes: Mutex<(bool, Vec<String>)>,
    /// What the turn did so far, and whether it was replaced: one lock, so a
    /// step never starts between the check and the stop ([`CancelFlag::supersede`]).
    steps: Mutex<Steps>,
}

#[derive(Debug, Default)]
struct Steps {
    /// A step other than looking was planned (it may be running).
    acted: bool,
    /// A step that ends the turn with an answer was planned.
    answered: bool,
    /// Stopped to be replaced by a carried-on request, not by him.
    superseded: bool,
}

/// What [`CancelFlag::supersede`] came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Supersede {
    /// The turn had done nothing yet: it stops, quietly, to be replaced.
    Replaced,
    /// It planned a step that acts (it may already have run): left alone.
    Acted,
    /// It planned its answer: left alone.
    Answered,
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
        let mut steps = self.0.steps.lock().unwrap();
        *steps = Steps::default();
        self.0.cancelled.store(false, Ordering::SeqCst);
        self.0.paused.store(false, Ordering::SeqCst);
        self.0.taken_over.store(false, Ordering::SeqCst);
        self.0.shared.store(false, Ordering::SeqCst);
    }
    /// Another assistant shares the turn's desktop and keyboard, for the rest
    /// of the turn: what it typed may still be there after it ended.
    pub fn share_desktop(&self) {
        self.0.shared.store(true, Ordering::SeqCst);
    }
    /// Whether only the turn itself can have used its keyboard since the steps
    /// it recorded: no other assistant, and no take-over it has not noted yet.
    pub fn keyboard_was_ours(&self) -> bool {
        ![&self.0.shared, &self.0.taken_over, &self.0.paused]
            .iter()
            .any(|b| b.load(Ordering::SeqCst))
    }
    /// The turn is about to plan a step other than looking (`answers`: one
    /// that ends it with an answer). False when it was stopped meanwhile:
    /// then the step must not happen. After this the turn is never replaced.
    pub fn begin_step(&self, answers: bool) -> bool {
        let mut steps = self.0.steps.lock().unwrap();
        if self.is_cancelled() {
            return false;
        }
        steps.acted = true;
        steps.answered |= answers;
        true
    }
    /// Stop the turn to replace it (the voice's carry-on), unless it already
    /// planned a step that acts or answers: then it is left running.
    pub fn supersede(&self) -> Supersede {
        let mut steps = self.0.steps.lock().unwrap();
        if steps.answered {
            return Supersede::Answered;
        }
        if steps.acted {
            return Supersede::Acted;
        }
        steps.superseded = true;
        self.cancel();
        Supersede::Replaced
    }
    /// Whether the turn was stopped by [`supersede`](Self::supersede).
    pub fn is_superseded(&self) -> bool {
        self.0.steps.lock().unwrap().superseded
    }
    /// A turn starts running under this flag.
    pub fn start_running(&self) {
        self.0.notes.lock().unwrap().0 = true;
    }
    /// The turn ended; returns what the user said that it did not get to read.
    pub fn finish_running(&self) -> Vec<String> {
        let mut n = self.0.notes.lock().unwrap();
        n.0 = false;
        std::mem::take(&mut n.1)
    }
    pub fn is_running(&self) -> bool {
        self.0.notes.lock().unwrap().0
    }
    /// Pass what the user just said to the running turn (read at its next step).
    /// False, and nothing kept, when no turn is running.
    pub fn note_if_running(&self, text: impl Into<String>) -> bool {
        let mut n = self.0.notes.lock().unwrap();
        if n.0 {
            n.1.push(text.into());
        }
        n.0
    }
    /// Pass a note to the next step whatever is running (tests, a turn about to start).
    pub fn add_note(&self, text: impl Into<String>) {
        self.0.notes.lock().unwrap().1.push(text.into());
    }
    /// What the user said since the last call, oldest first.
    pub fn take_notes(&self) -> Vec<String> {
        std::mem::take(&mut self.0.notes.lock().unwrap().1)
    }
    /// Hold the turn at its next checkpoint until [`resume`](Self::resume).
    pub fn pause(&self) {
        self.0.taken_over.store(true, Ordering::SeqCst);
        self.0.paused.store(true, Ordering::SeqCst);
    }
    pub fn resume(&self) {
        self.0.paused.store(false, Ordering::SeqCst);
        self.0.changed.notify_waiters();
    }
    pub fn is_paused(&self) -> bool {
        self.0.paused.load(Ordering::SeqCst)
    }
    /// Wait until the turn is asked to stop (at once when it already was).
    pub async fn cancelled(&self) {
        loop {
            let changed = self.0.changed.notified();
            if self.is_cancelled() {
                return;
            }
            changed.await;
        }
    }
    /// Wait while paused (cancelling also ends the wait). Returns whether the
    /// turn was paused since the last call, also when that is over already.
    pub async fn wait_while_paused(&self) -> bool {
        let mut waited = false;
        loop {
            let changed = self.0.changed.notified();
            if !self.is_paused() || self.is_cancelled() {
                return self.0.taken_over.swap(false, Ordering::SeqCst) || waited;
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

    #[test]
    fn notes_are_taken_once_in_order() {
        let f = CancelFlag::new();
        f.add_note("it's rover.epetalo.us");
        f.clone().add_note("on Discord");
        assert_eq!(f.take_notes(), ["it's rover.epetalo.us", "on Discord"]);
        assert!(f.take_notes().is_empty());
    }

    #[test]
    fn a_note_needs_a_running_turn() {
        let f = CancelFlag::new();
        assert!(!f.note_if_running("hello"));
        f.start_running();
        assert!(f.note_if_running("hello"));
        assert_eq!(f.finish_running(), ["hello"]);
        assert!(!f.is_running() && f.take_notes().is_empty());
    }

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
    async fn cancelled_waits_for_the_stop() {
        let f = CancelFlag::new();
        let g = f.clone();
        let waiter = tokio::spawn(async move { g.cancelled().await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(!waiter.is_finished());
        f.cancel();
        tokio::time::timeout(Duration::from_secs(1), waiter)
            .await
            .expect("woken")
            .unwrap();
        // Already stopped: no wait.
        tokio::time::timeout(Duration::from_millis(50), f.cancelled())
            .await
            .expect("at once");
    }

    #[test]
    fn a_turn_that_did_nothing_yet_is_replaced() {
        let f = CancelFlag::new();
        assert_eq!(f.supersede(), Supersede::Replaced);
        assert!(f.is_cancelled() && f.is_superseded());
        // Its next step does not start.
        assert!(!f.begin_step(false));
        // A new turn starts clean.
        f.reset();
        assert!(!f.is_cancelled() && !f.is_superseded());
    }

    #[test]
    fn a_turn_that_acted_or_answered_is_never_replaced() {
        let f = CancelFlag::new();
        assert!(f.begin_step(false));
        assert_eq!(f.supersede(), Supersede::Acted);
        assert!(!f.is_cancelled() && !f.is_superseded());
        assert!(f.begin_step(true));
        assert_eq!(f.supersede(), Supersede::Answered);
        f.reset();
        assert_eq!(f.supersede(), Supersede::Replaced);
    }

    #[test]
    fn a_plain_stop_is_not_a_replacement() {
        let f = CancelFlag::new();
        f.cancel();
        assert!(!f.begin_step(false));
        assert!(!f.is_superseded());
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
