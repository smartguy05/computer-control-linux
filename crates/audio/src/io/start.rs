//! How long the speaker takes to start a line: from the clip being queued on
//! an idle speaker to the device's callback first taking its samples (logged
//! as `voice timing: speaker start N ms`). Pure: instants are passed in, so
//! the speaker thread and the tests share it.

use std::time::{Duration, Instant};

/// Watches one start at a time.
#[derive(Debug, Default)]
pub struct StartClock {
    queued: Option<Instant>,
}

impl StartClock {
    /// Samples were queued at `at`; `was_empty` says the queue was empty
    /// before (only that starts a line: more of a playing line is no start).
    pub fn queued(&mut self, at: Instant, was_empty: bool) {
        if was_empty && self.queued.is_none() {
            self.queued = Some(at);
        }
    }

    /// The device took queued samples at `at`: the start's time, once per start.
    pub fn played(&mut self, at: Instant) -> Option<Duration> {
        self.queued.take().map(|q| at.saturating_duration_since(q))
    }

    /// The queue was cleared (a line interrupted): no start is pending.
    pub fn cleared(&mut self) {
        self.queued = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_line_on_an_idle_speaker_is_timed_once() {
        let mut c = StartClock::default();
        let t0 = Instant::now();
        c.queued(t0, true);
        // More of the same line while it waits or plays: not a new start.
        c.queued(t0 + ms(5), false);
        assert_eq!(c.played(t0 + ms(30)), Some(ms(30)));
        assert_eq!(c.played(t0 + ms(40)), None);
    }

    #[test]
    fn nothing_queued_is_no_start() {
        let mut c = StartClock::default();
        assert_eq!(c.played(Instant::now()), None);
        c.queued(Instant::now(), false);
        assert_eq!(c.played(Instant::now()), None, "more of a playing line");
    }

    #[test]
    fn an_interrupted_line_is_forgotten() {
        let mut c = StartClock::default();
        let t0 = Instant::now();
        c.queued(t0, true);
        c.cleared();
        assert_eq!(c.played(t0 + ms(10)), None);
        c.queued(t0 + ms(100), true);
        assert_eq!(c.played(t0 + ms(120)), Some(ms(20)));
    }
}
