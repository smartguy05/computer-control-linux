//! Steps wait for their announcement (`voice.narrate_steps`): an input step
//! the agent runs unasked goes through `Confirmer::before_input`, which waits
//! here until the announcement for it has started to play, so "Clicking
//! Reply." is heard before the window changes, even with a voice that takes a
//! second to start (the OpenAI voice).
//!
//! The session's event fan-out decides about each such step (`StepPlan::Runs`
//! input steps, in order, per worker) and [`push`](StepCues::push)es a
//! [`Cue`]: silent (nothing announced: paced out, background, no line) or
//! spoken, with a signal sent at the line's first audio (or dropped when it
//! will not play). [`before_input`](StepCues::before_input) takes the next cue
//! for its worker and waits for the longer of the pace's pause and the
//! announcement's start, never more than [`LONGEST_WAIT`] in all: the pause
//! and the announcement do not add up. A new turn clears the worker's cues.

use cc_core::event::WorkerId;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::{Notify, oneshot};
use tokio::time::{Instant, sleep_until, timeout_at};

/// The longest a step waits for its announcement to start (and for the
/// fan-out to decide about it).
pub const LONGEST_WAIT: Duration = Duration::from_secs(2);

/// What was decided about one step's announcement.
#[derive(Debug)]
pub enum Cue {
    /// Nothing is announced for it.
    Silent,
    /// Announced: a signal at its first audio (dropped if it never plays).
    Spoken(oneshot::Receiver<()>),
}

/// The cues waiting for their steps, per worker.
#[derive(Debug, Default)]
pub struct StepCues {
    queues: Mutex<HashMap<WorkerId, VecDeque<Cue>>>,
    arrived: Notify,
}

impl StepCues {
    /// A turn started or ended on `worker`: its old cues are gone.
    pub fn reset(&self, worker: WorkerId) {
        self.queues.lock().unwrap().remove(&worker);
    }

    /// The decision about `worker`'s next unasked input step.
    pub fn push(&self, worker: WorkerId, cue: Cue) {
        self.queues
            .lock()
            .unwrap()
            .entry(worker)
            .or_default()
            .push_back(cue);
        self.arrived.notify_waiters();
    }

    fn pop(&self, worker: WorkerId) -> Option<Cue> {
        self.queues.lock().unwrap().get_mut(&worker)?.pop_front()
    }

    /// Wait before `worker`'s step runs: the longer of `pause` and its
    /// announcement's start, at most [`LONGEST_WAIT`] for the announcement.
    pub async fn before_input(&self, worker: WorkerId, pause: Duration) {
        let start = Instant::now();
        let deadline = start + LONGEST_WAIT;
        let cue = loop {
            let arrived = self.arrived.notified();
            tokio::pin!(arrived);
            arrived.as_mut().enable();
            if let Some(cue) = self.pop(worker) {
                break cue;
            }
            if timeout_at(deadline, arrived).await.is_err() {
                break Cue::Silent;
            }
        };
        if let Cue::Spoken(started) = cue {
            let _ = timeout_at(deadline, started).await;
        }
        sleep_until(start + pause).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const PAUSE: Duration = Duration::from_millis(750);

    /// How long `before_input` took, with `act` run alongside it.
    async fn waited<F: std::future::Future<Output = ()>>(
        cues: &StepCues,
        pause: Duration,
        act: F,
    ) -> Duration {
        let start = Instant::now();
        tokio::join!(cues.before_input(0, pause), act);
        start.elapsed()
    }

    async fn after(ms: u64) {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_step_waits_only_for_the_pace() {
        let cues = StepCues::default();
        cues.push(0, Cue::Silent);
        assert_eq!(waited(&cues, PAUSE, async {}).await, PAUSE);
        cues.push(0, Cue::Silent);
        assert_eq!(
            waited(&cues, Duration::ZERO, async {}).await,
            Duration::ZERO
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_announcement_holds_the_step_until_it_starts() {
        // The OpenAI voice starts "Clicking Reply." after 1.2 s; the guided
        // pause alone (0.75 s) would click first.
        let cues = StepCues::default();
        let (tx, rx) = oneshot::channel();
        cues.push(0, Cue::Spoken(rx));
        let took = waited(&cues, PAUSE, async {
            after(1_200).await;
            let _ = tx.send(());
        })
        .await;
        assert_eq!(took, Duration::from_millis(1_200));
    }

    #[tokio::test(start_paused = true)]
    async fn a_quick_announcement_and_the_pause_do_not_add_up() {
        let cues = StepCues::default();
        let (tx, rx) = oneshot::channel();
        cues.push(0, Cue::Spoken(rx));
        let took = waited(&cues, PAUSE, async {
            after(100).await;
            let _ = tx.send(());
        })
        .await;
        assert_eq!(took, PAUSE, "the announcement plays during the pause");
        // Under a pace with no pause the step waits for the start alone.
        let (tx, rx) = oneshot::channel();
        cues.push(0, Cue::Spoken(rx));
        let took = waited(&cues, Duration::ZERO, async {
            after(300).await;
            let _ = tx.send(());
        })
        .await;
        assert_eq!(took, Duration::from_millis(300));
    }

    #[tokio::test(start_paused = true)]
    async fn never_more_than_the_longest_wait() {
        let cues = StepCues::default();
        let (_held, rx) = oneshot::channel::<()>();
        cues.push(0, Cue::Spoken(rx));
        assert_eq!(waited(&cues, PAUSE, async {}).await, LONGEST_WAIT);
        // No decision at all (it never comes).
        assert_eq!(waited(&cues, PAUSE, async {}).await, LONGEST_WAIT);
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_that_will_not_play_does_not_hold_the_step() {
        let cues = StepCues::default();
        let (tx, rx) = oneshot::channel::<()>();
        drop(tx);
        cues.push(0, Cue::Spoken(rx));
        assert_eq!(waited(&cues, PAUSE, async {}).await, PAUSE);
    }

    #[tokio::test(start_paused = true)]
    async fn the_decision_may_come_after_the_step_asks() {
        let cues = Arc::new(StepCues::default());
        let pusher = cues.clone();
        let took = waited(&cues, Duration::ZERO, async move {
            after(5).await;
            pusher.push(0, Cue::Silent);
        })
        .await;
        assert_eq!(took, Duration::from_millis(5));
    }

    #[tokio::test(start_paused = true)]
    async fn each_worker_has_its_own_cues_and_a_new_turn_clears_them() {
        let cues = StepCues::default();
        let (_held, rx) = oneshot::channel::<()>();
        cues.push(7, Cue::Spoken(rx));
        cues.push(0, Cue::Silent);
        assert_eq!(
            waited(&cues, Duration::ZERO, async {}).await,
            Duration::ZERO
        );
        cues.reset(7);
        cues.push(7, Cue::Silent);
        let start = Instant::now();
        cues.before_input(7, Duration::ZERO).await;
        assert_eq!(
            start.elapsed(),
            Duration::ZERO,
            "the old cue went with its turn"
        );
    }
}
