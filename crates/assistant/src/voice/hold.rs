//! Holding our own lines back while he is heard: on speakers a line that
//! starts while his words are recorded would be in the clip and transcribed
//! as his. So while any recording of his is heard ([`Voice::hearing_him`]:
//! a command after the wake word or the Talk key, with its transcription,
//! the "went on talking" backlog and the graded wait; a follow-up; a
//! carry-on) a line about to start (narration, "Still working on it.", a
//! scheduled delivery, a background reply, a spoken question) waits, up to
//! the recording's own limit; then it plays, and the recording it would be
//! in is dropped (`until_saying`, `until_new_line`). A stop ends the wait
//! at once. The wait is in the turn timing line (`held for him`).

use super::{Voice, carry_on};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::time::Instant;

/// How often a held line looks whether he has finished.
const POLL: Duration = Duration::from_millis(20);

/// Past the longest command (`voice.max_command_secs`), how long a line may
/// still wait for it: the wait for him to start (6-8 s), its transcription
/// on an older PC (a few seconds) and the graded wait (`thinking_pause_ms`,
/// 4 s by default).
const AFTER_COMMAND: Duration = Duration::from_secs(20);

/// Marks him as being heard while it lives: our lines wait, up to its limit.
pub(super) struct Hearing<'a> {
    voice: &'a Voice,
    limit: Duration,
}

impl Drop for Hearing<'_> {
    fn drop(&mut self) {
        let mut heard = self.voice.hearing.lock().unwrap();
        if let Some(i) = heard.iter().position(|l| *l == self.limit) {
            heard.swap_remove(i);
        }
    }
}

impl Voice {
    /// He is being heard until the guard is dropped; a line waits for him
    /// up to `limit`.
    pub(super) fn hearing_him(&self, limit: Duration) -> Hearing<'_> {
        self.hearing.lock().unwrap().push(limit);
        Hearing { voice: self, limit }
    }

    /// How long a line may wait for a command or a follow-up being heard.
    pub(super) fn command_hold(&self) -> Duration {
        Duration::from_secs(self.cfg.voice.max_command_secs.into()) + AFTER_COMMAND
    }

    /// Whether he is being heard now (a recording of his, or its
    /// transcription).
    pub(super) fn is_hearing_him(&self) -> bool {
        !self.hearing.lock().unwrap().is_empty()
    }

    /// How long a line may wait for him now (none: he is not being heard).
    fn hold_limit(&self) -> Option<Duration> {
        self.hearing.lock().unwrap().iter().copied().max()
    }

    /// The number of lines begun so far ([`until_new_line`](Self::until_new_line)).
    pub(super) fn lines_begun(&self) -> u64 {
        self.lines.load(Ordering::SeqCst)
    }

    /// Returns once a line begins after `seen` lines had: a recording of
    /// his that it would be in is not taken.
    pub(super) async fn until_new_line(&self, seen: u64) {
        while self.lines_begun() == seen {
            tokio::time::sleep(POLL).await;
        }
    }

    /// Wait while he is heard, up to the recording's limit
    /// ([`hearing_him`](Self::hearing_him)), or until a stop changes the
    /// speech `generation`. How long it waited.
    pub(super) async fn hold_for_him(&self, generation: u64) -> Duration {
        let started = Instant::now();
        let mut waited = false;
        loop {
            if !carry_on::holds(self.hold_limit(), started.elapsed())
                || self.speech.load(Ordering::SeqCst) != generation
            {
                break;
            }
            waited = true;
            tokio::time::sleep(POLL).await;
        }
        if !waited {
            return Duration::ZERO;
        }
        let held = started.elapsed();
        tracing::info!(
            "voice: a line waited {} ms while he spoke",
            held.as_millis()
        );
        self.clock.held(held);
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::config::{Config, VoiceMode};
    use std::sync::Arc;

    fn voice() -> Arc<Voice> {
        let mut cfg = Config::default();
        cfg.voice.mode = VoiceMode::Pipeline;
        cfg.voice.wake = true;
        cfg.voice.output_device = "no such speaker (test)".into();
        Voice::new(
            &cfg,
            async_channel::unbounded().0,
            Arc::new(crate::NoSecrets),
        )
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[tokio::test]
    async fn a_line_starts_at_once_when_he_is_not_going_on() {
        let v = voice();
        assert_eq!(v.hold_for_him(0).await, Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_waits_until_he_has_finished() {
        let v = voice();
        let held = tokio::spawn({
            let v = v.clone();
            async move {
                let _hearing = v.hearing_him(carry_on::HOLD);
                tokio::time::sleep(ms(200)).await;
            }
        });
        let line = tokio::spawn({
            let v = v.clone();
            async move {
                tokio::time::sleep(ms(1)).await;
                v.hold_for_him(0).await
            }
        });
        held.await.unwrap();
        let held = line.await.unwrap();
        assert!(held >= ms(150) && held < ms(600), "{held:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_waits_no_longer_than_the_hold() {
        let v = voice();
        let _hearing = v.hearing_him(carry_on::HOLD);
        let held = v.hold_for_him(0).await;
        assert!(held >= carry_on::HOLD, "{held:?}");
        assert!(held < carry_on::HOLD + ms(300), "{held:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_stop_ends_the_wait() {
        let v = voice();
        let _hearing = v.hearing_him(carry_on::HOLD);
        let held = tokio::spawn({
            let v = v.clone();
            async move { v.hold_for_him(0).await }
        });
        tokio::time::sleep(ms(100)).await;
        v.interrupt_speech();
        let held = held.await.unwrap();
        assert!(held < ms(500), "{held:?}");
    }
}
