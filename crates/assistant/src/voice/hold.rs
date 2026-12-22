//! Holding our own lines back while he carries on (`carry_on.rs`): on
//! speakers a line that starts while his carry-on is recorded would be in
//! the clip, so the recording is dropped and he must say the wake word
//! again. So a line about to start (narration, "Still working on it.", the
//! reply's first sentence, a spoken question) waits while he is heard, up
//! to [`HOLD`](super::carry_on::HOLD); then it plays as before. The wait is
//! in the turn timing line (`held for him`).

use super::{Voice, carry_on};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::time::Instant;

/// How often a held line looks whether he has finished.
const POLL: Duration = Duration::from_millis(20);

impl Voice {
    /// Wait while his carry-on is recorded, up to `carry_on::HOLD`, or
    /// until a stop changes the speech `generation`. How long it waited.
    pub(super) async fn hold_for_him(&self, generation: u64) -> Duration {
        let started = Instant::now();
        let mut waited = false;
        loop {
            let hearing = self.carry.lock().unwrap().is_hearing();
            if !carry_on::holds(hearing, started.elapsed())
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
            "voice: a line waited {} ms while he went on",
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
        v.carry.lock().unwrap().hearing(true);
        let held = tokio::spawn({
            let v = v.clone();
            async move { v.hold_for_him(0).await }
        });
        tokio::time::sleep(ms(200)).await;
        v.carry.lock().unwrap().hearing(false);
        let held = held.await.unwrap();
        assert!(held >= ms(200) && held < ms(600), "{held:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_waits_no_longer_than_the_hold() {
        let v = voice();
        v.carry.lock().unwrap().hearing(true);
        let held = v.hold_for_him(0).await;
        assert!(held >= carry_on::HOLD, "{held:?}");
        assert!(held < carry_on::HOLD + ms(300), "{held:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_stop_ends_the_wait() {
        let v = voice();
        v.carry.lock().unwrap().hearing(true);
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
