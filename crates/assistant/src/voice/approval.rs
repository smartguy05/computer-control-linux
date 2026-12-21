//! The voice's half of spoken approvals (`approve::VoiceHearing` calls these):
//! saying a question through the speech queue and knowing it played to the end,
//! listening for one answer on the shared `MicHub`, and the stopped cue.
//!
//! Sharing the microphone: the question listens on its own `MicHub`
//! subscription. While it does, the approval [`Floor`](crate::approve::Floor)
//! is open and the hands-free loop (`listen.rs`) only resets its wake detector:
//! no wake word, no follow-up, nothing submitted. A wake word + "stop" is heard
//! by the question itself (`interpret` gives Stop).

use super::Voice;
use crate::VoiceState;
use crate::approve::{Heard, record, window};
use cc_audio::tones;
use cc_core::config::VoiceMode;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Longest answer recorded: answers are a few words.
const ANSWER_MAX_MS: u32 = 10_000;

/// How long the stopped cue waits, so the Stop key's path (which clears the
/// speaker) has run first.
const STOPPED_CUE_DELAY: Duration = Duration::from_millis(250);

/// Puts the voice state back to rest when listening ends or is dropped.
struct AtRest<'a>(&'a Voice);

impl Drop for AtRest<'_> {
    fn drop(&mut self) {
        self.0.state(self.0.rest_state());
    }
}

/// Stops a question still playing when it is no longer wanted (under `both`
/// the card answered first and the question's future was dropped).
struct Hush<'a>(&'a Voice, bool);

impl Drop for Hush<'_> {
    fn drop(&mut self) {
        if self.1 {
            self.0.interrupt_speech();
        }
    }
}

impl Voice {
    /// Say `line` after anything already queued, and return true once it has
    /// played to the very end. False when it could not be played (voice off, no
    /// speaker, a live session, synthesis failed, interrupted by Stop). Spoken
    /// even with `voice.speak_replies` off: the user chose to answer by voice.
    pub(crate) async fn ask_aloud(&self, line: &str) -> bool {
        if self.cfg.voice.mode == VoiceMode::Off || line.trim().is_empty() {
            return false;
        }
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = tx.send(line.to_string());
        drop(tx);
        let generation = self.speech.load(Ordering::SeqCst);
        let mut hush = Hush(self, true);
        let played = self.play_from(rx, false, generation).await;
        hush.1 = false;
        played
    }

    /// Play the `waiting` tone, then listen without the wake word for one
    /// answer that starts within `window`, once the tone has finished plus
    /// `window::GUARD`. What was captured before that is drained and dropped.
    pub(crate) async fn approval_answer(&self, window: Duration) -> Heard {
        let hub = match self.hub() {
            Ok(h) => h,
            Err(e) => return Heard::Failed(e.to_string()),
        };
        // Subscribed before the tone, so its echo is in the queue to be dropped.
        let mut rx = hub.subscribe();
        *self.follow_up_until.lock().unwrap() = None;
        let _rest = AtRest(self);
        self.state(VoiceState::Listening);
        self.chime(tones::waiting());
        if let Some(s) = &self.speaker {
            s.wait().await;
        }
        let opens = window::opens_at(tokio::time::Instant::now());
        let thrown = window::discard_until(&mut rx, opens).await;
        tracing::debug!("spoken approval: dropped {thrown} chunks from before the window");
        let mut vad = self.vad_config();
        vad.max_ms = vad.max_ms.min(ANSWER_MAX_MS);
        let clip = match record::answer(&mut rx, vad, window, || self.is_speaking()).await {
            Ok(Some(clip)) => clip,
            Ok(None) => return Heard::Nothing,
            Err(e) => return Heard::Failed(e),
        };
        drop(rx);
        self.state(VoiceState::Thinking);
        match self.stt.transcribe(&clip).await {
            Ok(text) => Heard::Said(text),
            Err(e) => Heard::Failed(e.to_string()),
        }
    }

    /// The `stopped` cue, just after the Stop key's path has cleared the speaker.
    pub(crate) fn stopped_cue(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(STOPPED_CUE_DELAY).await;
            me.chime(tones::stopped());
        });
    }
}
