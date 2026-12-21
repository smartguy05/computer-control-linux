//! "Still working on it." (SPEC §5.2): when a foreground turn has worked for
//! [`Patience::first`] with nothing said, say so once, then at most every
//! [`Patience::every`]. Never over speech, during a question, while the user
//! speaks, or for background work: the session asks [`StillWorking::due`] with
//! `quiet` false then, which also restarts the wait (the silence is counted
//! from when they end), as does anything said ([`StillWorking::heard`]).
//!
//! On `tokio::time::Instant`, so the session's timer runs on tokio's clock and
//! tests pause it.

use std::time::Duration;
use tokio::time::Instant;

/// What is said.
pub const STILL_WORKING: &str = "Still working on it.";

/// How long to wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patience {
    /// Silence at the start of a turn before the first "Still working on it."
    pub first: Duration,
    /// Silence between later ones.
    pub every: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            first: Duration::from_secs(6),
            every: Duration::from_secs(20),
        }
    }
}

/// One foreground turn's "still working" timer.
#[derive(Debug)]
pub struct StillWorking {
    patience: Patience,
    /// When the current silence began (the turn's start, or the last thing said).
    quiet_since: Instant,
    said: bool,
}

impl StillWorking {
    /// A turn that started at `now`.
    pub fn new(patience: Patience, now: Instant) -> Self {
        Self {
            patience,
            quiet_since: now,
            said: false,
        }
    }

    /// Something was said or played at `now` (a narration, a question, a tone
    /// does not count): the silence starts again.
    pub fn heard(&mut self, now: Instant) {
        self.quiet_since = now;
    }

    /// Whether to say [`STILL_WORKING`] at `now`. `quiet` is false while
    /// speech plays, a question is open, the user speaks, or the work is in
    /// the background: then it is never due, and the silence starts again.
    /// True at most once per wait; it restarts the wait.
    pub fn due(&mut self, now: Instant, quiet: bool) -> bool {
        if !quiet {
            self.quiet_since = now;
            return false;
        }
        let wait = if self.said {
            self.patience.every
        } else {
            self.patience.first
        };
        if now.saturating_duration_since(self.quiet_since) < wait {
            return false;
        }
        self.said = true;
        self.quiet_since = now;
        true
    }
}

/// How often [`watch`] looks at the clock.
pub const TICK: Duration = Duration::from_millis(250);

/// Run one turn's timer until dropped: `say` "Still working on it." when it is
/// due. `last_line` is when a line was last handed to the voice (anything said
/// restarts the wait); `quiet` is false over speech or a question.
pub async fn watch<F: std::future::Future<Output = ()>>(
    patience: Patience,
    last_line: impl Fn() -> Option<Instant>,
    quiet: impl Fn() -> bool,
    say: impl Fn() -> F,
) {
    let mut timer = StillWorking::new(patience, Instant::now());
    let mut seen = last_line();
    loop {
        tokio::time::sleep(TICK).await;
        let latest = last_line();
        if latest != seen {
            if let Some(at) = latest {
                timer.heard(at);
            }
            seen = latest;
        }
        if timer.due(Instant::now(), quiet()) {
            say().await;
            seen = last_line();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[tokio::test(start_paused = true)]
    async fn the_watch_speaks_when_due_and_hears_what_was_said() {
        let said = Arc::new(AtomicUsize::new(0));
        let quiet = Arc::new(AtomicBool::new(true));
        let line: Arc<Mutex<Option<Instant>>> = Arc::default();
        let task = {
            let (said, quiet, line) = (said.clone(), quiet.clone(), line.clone());
            tokio::spawn(async move {
                watch(
                    Patience::default(),
                    || *line.lock().unwrap(),
                    || quiet.load(Ordering::SeqCst),
                    || {
                        said.fetch_add(1, Ordering::SeqCst);
                        *line.lock().unwrap() = Some(Instant::now());
                        async {}
                    },
                )
                .await;
            })
        };
        tokio::time::sleep(MS(5_000)).await;
        // A narration at 5 s restarts the wait.
        *line.lock().unwrap() = Some(Instant::now());
        tokio::time::sleep(MS(5_000)).await;
        assert_eq!(
            said.load(Ordering::SeqCst),
            0,
            "only 5 s since the narration"
        );
        tokio::time::sleep(MS(1_500)).await;
        assert_eq!(said.load(Ordering::SeqCst), 1);
        // Over speech or a question: nothing.
        quiet.store(false, Ordering::SeqCst);
        tokio::time::sleep(MS(60_000)).await;
        assert_eq!(said.load(Ordering::SeqCst), 1);
        quiet.store(true, Ordering::SeqCst);
        tokio::time::sleep(MS(500)).await;
        assert_eq!(said.load(Ordering::SeqCst), 1, "the silence starts again");
        tokio::time::sleep(MS(20_000)).await;
        assert_eq!(said.load(Ordering::SeqCst), 2, "20 s of silence since");
        task.abort();
    }

    const MS: fn(u64) -> Duration = Duration::from_millis;

    async fn at(ms: u64) -> Instant {
        tokio::time::advance(MS(ms)).await;
        Instant::now()
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_before_six_seconds_then_once() {
        let mut w = StillWorking::new(Patience::default(), Instant::now());
        assert!(!w.due(at(5_900).await, true));
        assert!(w.due(at(200).await, true), "6.1 s of silence");
        assert!(!w.due(at(100).await, true), "once, not every tick");
        assert!(!w.due(at(19_000).await, true));
    }

    #[tokio::test(start_paused = true)]
    async fn then_at_most_every_twenty_seconds() {
        let mut w = StillWorking::new(Patience::default(), Instant::now());
        assert!(w.due(at(6_000).await, true));
        assert!(!w.due(at(19_900).await, true));
        assert!(w.due(at(100).await, true), "20 s after the first");
        assert!(!w.due(at(1_000).await, true));
        assert!(w.due(at(19_000).await, true));
    }

    #[tokio::test(start_paused = true)]
    async fn never_over_speech_a_question_or_background_work() {
        let mut w = StillWorking::new(Patience::default(), Instant::now());
        assert!(!w.due(at(7_000).await, false));
        assert!(!w.due(at(30_000).await, false));
        // Quiet again: the silence is counted from then.
        assert!(!w.due(at(10).await, true));
        assert!(!w.due(at(5_000).await, true));
        assert!(w.due(at(1_000).await, true), "6 s after the speech ended");
    }

    #[tokio::test(start_paused = true)]
    async fn anything_said_restarts_the_wait() {
        let mut w = StillWorking::new(Patience::default(), Instant::now());
        w.heard(at(5_000).await);
        assert!(
            !w.due(at(5_000).await, true),
            "only 5 s since the narration"
        );
        assert!(w.due(at(1_100).await, true));
    }

    #[tokio::test(start_paused = true)]
    async fn the_waits_are_configurable() {
        let patience = Patience {
            first: MS(1_000),
            every: MS(2_000),
        };
        let mut w = StillWorking::new(patience, Instant::now());
        assert!(w.due(at(1_000).await, true));
        assert!(!w.due(at(1_500).await, true));
        assert!(w.due(at(500).await, true));
    }
}
