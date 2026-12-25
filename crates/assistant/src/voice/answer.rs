//! The time he has to answer a question of ours.

use super::Voice;
use std::time::{Duration, Instant};

/// How long after a question he may still answer it where no follow-up window
/// says so (no wake word: he reaches for the Talk key or the text box).
pub(super) const ANSWER: Duration = Duration::from_secs(6);

impl Voice {
    /// Whether the last line, a question, may still be about to be answered:
    /// it waits its turn, is being said, or was said a moment ago.
    pub(crate) fn may_be_answered(&self) -> bool {
        // A line holds the queue from before its first sound to its end.
        if self.is_speaking() || self.queue.try_lock().is_err() {
            true
        } else if self.cfg.voice.wake && self.cfg.voice.follow_up_ms > 0 {
            self.in_follow_up()
        } else {
            let over = *self.line_over.lock().unwrap();
            over.is_some_and(|at| at.elapsed() < ANSWER)
        }
    }

    /// A line was said, or shown in place of that.
    pub(super) fn line_is_over(&self) {
        *self.line_over.lock().unwrap() = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::slow;
    use super::*;

    /// The download's end must not come right behind the question, while that
    /// is still being said.
    #[tokio::test]
    async fn a_question_is_open_while_it_is_said_and_a_while_after() {
        let voice = slow(Duration::from_millis(300));
        assert!(!voice.may_be_answered());
        let line = tokio::spawn({
            let voice = voice.clone();
            async move { voice.finish("Do you want 14.3 or 15.2?").await }
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!line.is_finished() && voice.may_be_answered(), "being said");
        line.await.unwrap();
        assert!(voice.may_be_answered(), "just said");
        *voice.line_over.lock().unwrap() = Instant::now().checked_sub(ANSWER);
        assert!(!voice.may_be_answered(), "not for ever");
    }
}
