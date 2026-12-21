//! The optional idle reminder of the wake word (SPEC §5.2,
//! `voice.idle_reminder_minutes`, 0 = off; the eyes-free profile leaves it off):
//! "Say 'Juniper' when you need me." after that long with nothing said or done.
//! There is no notion of quiet hours in the app, so none is invented here.

use std::time::Duration;
use tokio::time::Instant;

/// The reminder for the enrolled wake phrase. `None` without one (hands-free
/// off): there is nothing to remind of.
pub fn reminder(phrase: Option<&str>) -> Option<String> {
    let phrase = phrase?.trim();
    if phrase.is_empty() {
        return None;
    }
    let name: Vec<String> = phrase
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
        .collect();
    Some(format!("Say '{}' when you need me.", name.join(" ")))
}

/// When the reminder is due.
#[derive(Debug)]
pub struct IdleReminder {
    after: Option<Duration>,
    last: Instant,
}

impl IdleReminder {
    /// From `voice.idle_reminder_minutes` (0 = never), counting from `now`.
    pub fn new(minutes: u32, now: Instant) -> Self {
        Self {
            after: (minutes > 0).then(|| Duration::from_secs(u64::from(minutes) * 60)),
            last: now,
        }
    }

    /// Something was said or done at `now` (by the user or the assistant).
    pub fn activity(&mut self, now: Instant) {
        self.last = now;
    }

    /// Whether to remind at `now`; it counts as activity when it is.
    pub fn due(&mut self, now: Instant) -> bool {
        match self.after {
            Some(after) if now.saturating_duration_since(self.last) >= after => {
                self.last = now;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    #[test]
    fn the_reminder_names_the_wake_word() {
        assert_eq!(
            reminder(Some("juniper")).as_deref(),
            Some("Say 'Juniper' when you need me.")
        );
        assert_eq!(reminder(None), None);
        assert_eq!(reminder(Some("  ")), None);
    }

    #[tokio::test(start_paused = true)]
    async fn off_by_default() {
        let mut r = IdleReminder::new(0, Instant::now());
        tokio::time::advance(MIN * 600).await;
        assert!(!r.due(Instant::now()));
    }

    #[tokio::test(start_paused = true)]
    async fn after_the_quiet_minutes_once_then_again_after_as_long() {
        let mut r = IdleReminder::new(30, Instant::now());
        tokio::time::advance(MIN * 29).await;
        assert!(!r.due(Instant::now()));
        tokio::time::advance(MIN).await;
        assert!(r.due(Instant::now()));
        assert!(!r.due(Instant::now()), "once");
        tokio::time::advance(MIN * 30).await;
        assert!(r.due(Instant::now()));
    }

    #[tokio::test(start_paused = true)]
    async fn anything_said_or_done_restarts_the_wait() {
        let mut r = IdleReminder::new(10, Instant::now());
        tokio::time::advance(MIN * 9).await;
        r.activity(Instant::now());
        tokio::time::advance(MIN * 9).await;
        assert!(!r.due(Instant::now()));
        tokio::time::advance(MIN).await;
        assert!(r.due(Instant::now()));
    }
}
