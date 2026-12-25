//! [`Hush`]: one question's speech, silenced the moment the question is
//! answered by any route (a card or panel button, the big key, a spoken
//! answer, Skip, Stop, the step's task stopped or gone).
//!
//! A line spoken with a hush ([`Voice::ask_until`]) is never started once it
//! is silenced (an answer that came before the question began), and stops at
//! once while it plays: its audio is cleared from the speaker. Only its own
//! audio: a line holds the speech queue while it plays, so nothing else is in
//! the speaker then, and a line still waiting its turn is simply dropped,
//! never cutting off the line that is playing (B2, the owner: "after clicking
//! approve it still continued to read the long command").

use super::Voice;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// One question's speech (cheap to clone; the clones are one hush).
#[derive(Debug, Clone, Default)]
pub struct Hush(Arc<Inner>);

#[derive(Debug, Default)]
struct Inner {
    silenced: AtomicBool,
    /// One of its lines is playing now.
    playing: AtomicBool,
}

impl Hush {
    pub fn new() -> Self {
        Self::default()
    }

    /// Its question was answered: nothing more of it is said.
    pub fn silence(&self) {
        self.0.silenced.store(true, Ordering::SeqCst);
    }

    pub fn is_silenced(&self) -> bool {
        self.0.silenced.load(Ordering::SeqCst)
    }

    pub(super) fn set_playing(&self, on: bool) {
        self.0.playing.store(on, Ordering::SeqCst);
    }

    pub(super) fn is_playing(&self) -> bool {
        self.0.playing.load(Ordering::SeqCst)
    }
}

/// Silences its hush when dropped (the question's owner went away).
pub struct SilenceOnDrop(pub Hush);

impl Drop for SilenceOnDrop {
    fn drop(&mut self) {
        self.0.silence();
    }
}

impl Voice {
    /// Say `text` like a reply (a plain "yes" works right after it) unless
    /// `hush` is silenced, and stop it the moment it is.
    pub async fn ask_until(&self, text: &str, hush: &Hush) {
        if hush.is_silenced() || text.trim().is_empty() {
            return;
        }
        self.say_hushed(text, hush).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::RecordingSounds;
    use cc_core::config::{Config, VoiceMode};

    fn voice() -> (Arc<Voice>, Arc<RecordingSounds>) {
        let mut cfg = Config::default();
        cfg.voice.mode = VoiceMode::Pipeline;
        cfg.voice.output_device = "no such speaker (test)".into();
        let v = Voice::new(
            &cfg,
            async_channel::unbounded().0,
            Arc::new(crate::NoSecrets),
        );
        let sounds = Arc::new(RecordingSounds::default());
        v.set_sounds(sounds.clone());
        (v, sounds)
    }

    #[tokio::test]
    async fn an_answered_question_is_never_started() {
        let (v, sounds) = voice();
        let hush = Hush::new();
        let clone = hush.clone();
        clone.silence();
        assert!(hush.is_silenced(), "the clones are one hush");
        v.ask_until(
            "Your background task wants to list the files here. Shall I let it?",
            &hush,
        )
        .await;
        assert!(sounds.lines().is_empty(), "{:?}", sounds.lines());
    }

    #[tokio::test]
    async fn an_open_question_is_said() {
        let (v, sounds) = voice();
        let hush = Hush::new();
        v.ask_until("Shall I let it?", &hush).await;
        assert_eq!(sounds.lines(), ["Shall I let it?"]);
        drop(SilenceOnDrop(hush.clone()));
        assert!(hush.is_silenced());
    }
}
