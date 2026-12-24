//! After the wake word: the pill shows Listening at once and the connections
//! are warmed (with nothing of what he says: `warm`). A confident detection is
//! taken as before. A doubtful one is double-checked by local whisper ("does it
//! hear the phrase in that moment?") while his words queue in the microphone's
//! channel; nothing is recorded, transcribed or sent, and no tock plays, until
//! the check accepts. A rejection is silent and leaves every queued sample to
//! the wake word detector, so a real "Juniper" said just after a look-alike is
//! still heard. A check that fails, or has no verdict [`WAKE_CHECK_TIMEOUT`]
//! after the detection, lets the command through (fails open, as before); the
//! check given up on is ended (whisper is killed with it).
//!
//! A doubtful detection said over our own line pauses the line while it is
//! checked (the speaker's queue holds still, `Paused`): what queues
//! meanwhile is his words, not our reply over them, and a look-alike's
//! line goes on where it held. Whether we were heard is noted at the
//! detection, so the command's pre-roll is cleaned of our words
//! (`gate::after_wake`) even when the line ended during the check.
//!
//! Taking the queued audio after the verdict costs nothing: the recorder reads
//! what queued at once, so the command still ends when he stops talking or
//! when the check ends, whichever is later.

use super::{Voice, gate};
use crate::VoiceState;
use cc_core::traits::AudioClip;
use cc_core::workers::Coordinator;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Longest the double check may take, from the detection, before the command
/// is taken anyway (fails open, as a failed check does). Only a hung or
/// overloaded whisper reaches it: whisper on a one-second clip takes about
/// 1-3 s on an older dual-core PC, and a verdict thrown away would let a
/// look-alike through.
pub(super) const WAKE_CHECK_TIMEOUT: Duration = Duration::from_secs(6);

/// What a detection came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Woke {
    /// The check rejected it: nothing taken from the microphone's queue.
    LookAlike,
    /// It stood; whether a command was submitted.
    Command { submitted: bool },
}

impl Voice {
    /// Open connections ahead of the request: the reply voice's socket and the
    /// session's hook (the model's and speech to text's hosts). Nothing of his
    /// is sent, and nothing waits for it.
    pub(super) fn warm(&self) {
        if let Some(f) = self.on_warm.get() {
            f();
        }
        let tts = self.tts.clone();
        tokio::spawn(async move {
            if let Err(e) = tts.warm().await {
                tracing::debug!("warming the reply voice failed: {e}");
            }
        });
    }

    /// Second check on a detection: does whisper hear the phrase in that moment? The
    /// acoustic detector alone also fires on look-alikes ("paper", "June"). Fails
    /// open if whisper itself fails, so hands-free never silently stops working.
    async fn wake_confirmed(&self, heard: &AudioClip, phrase: &str, score: f32) -> bool {
        let Some(verifier) = &self.verifier else {
            return true;
        };
        let started = Instant::now();
        let checked = verifier.transcribe(heard).await;
        let took = started.elapsed();
        tracing::info!("voice timing: wake word check {} ms", took.as_millis());
        self.clock.wake_checked(took);
        match checked {
            Ok(t) if gate::heard_phrase(&t, phrase) => true,
            Ok(t) => {
                // Often overheard speech: its words only at DEBUG.
                tracing::info!("hands-free: ignored a look-alike (score {score:.2})");
                tracing::debug!("hands-free: the look-alike was heard as {:?}", t.trim());
                false
            }
            Err(e) => {
                tracing::warn!("wake word check failed ({e}); accepting the detection");
                true
            }
        }
    }

    /// The wake word stands: stop any reply being spoken, close the follow-up.
    fn wake_accepted(&self, score: f32) {
        tracing::info!("hands-free: wake word (score {score:.2})");
        self.interrupt_speech();
        *self.follow_up_until.lock().unwrap() = None;
    }

    /// After a wake word detection scoring `score`: show Listening at once
    /// (warming the connections), double-check a doubtful detection while
    /// his words queue in `rx`, then record, transcribe and submit the command
    /// (see the module's notes). A rejected detection is dropped silently with
    /// `rx` untouched. A Stop ends all of it at once.
    pub(super) async fn wake_command(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        heard: AudioClip,
        phrase: &str,
        score: f32,
        coordinator: &Coordinator,
    ) -> Woke {
        self.until_stopped(self.wake_command_now(rx, prefix, heard, phrase, score, coordinator))
            .await
            .unwrap_or(Woke::Command { submitted: false })
    }

    /// [`wake_command`](Self::wake_command) without a Stop.
    async fn wake_command_now(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        heard: AudioClip,
        phrase: &str,
        score: f32,
        coordinator: &Coordinator,
    ) -> Woke {
        let detected = Instant::now();
        self.clock.wake_heard(detected);
        self.warm();
        // The listening cue: the pill, at once.
        self.state(VoiceState::Listening);
        self.clock.listening(Instant::now());
        // Said over our own voice (a barge-in): its pre-roll holds our
        // words. Noted now: the line may end while the name is checked.
        let over_us = self.hears_itself();
        let checked =
            self.verifier.is_some() && !gate::confident(score, self.cfg.voice.wake_threshold);
        if checked {
            // Our line holds still while the name is checked (`Paused`), so
            // what queues meanwhile is his words, not ours over them.
            let _paused = over_us.then(|| Paused::new(self));
            let left = WAKE_CHECK_TIMEOUT.saturating_sub(detected.elapsed());
            let verdict = tokio::time::timeout(left, self.wake_confirmed(&heard, phrase, score));
            if !self.verdict(verdict.await) {
                // A look-alike: the line goes on from where it held.
                return self.rejected();
            }
            // It stands: the line is cut off before it would go on.
            self.wake_accepted(score);
        } else {
            // A reply being spoken stops only once the wake word stands, as
            // before: a look-alike never cuts it off.
            self.wake_accepted(score);
        }
        let wait = Duration::from_secs(6);
        let wake = super::listen::Wake { phrase, over_us };
        let command = self
            .record_command(rx, prefix, wait, Some(wake), true)
            .await;
        let submitted = self.take_command(command, coordinator).await;
        if !submitted {
            self.chime(super::Tone::Done);
        }
        Woke::Command { submitted }
    }

    /// The check's verdict; none in time lets the command through.
    fn verdict(&self, checked: Result<bool, tokio::time::error::Elapsed>) -> bool {
        checked.unwrap_or_else(|_| {
            tracing::info!("hands-free: the wake word check took too long; accepting it");
            true
        })
    }

    /// A look-alike: nothing said, played or submitted.
    fn rejected(&self) -> Woke {
        self.clock.dropped();
        self.state(self.rest_state());
        Woke::LookAlike
    }
}

/// Holds the speaker's queue while it lives (`cc_audio::Speaker::pause`):
/// our line stops coming out where it is, and goes on when this is dropped
/// unless it was cut off meanwhile.
struct Paused<'a>(&'a Voice);

impl<'a> Paused<'a> {
    fn new(voice: &'a Voice) -> Self {
        if let Some(s) = &voice.speaker {
            s.pause(true);
        }
        Self(voice)
    }
}

impl Drop for Paused<'_> {
    fn drop(&mut self) {
        if let Some(s) = &self.0.speaker {
            s.pause(false);
        }
    }
}

#[cfg(test)]
#[path = "wake_tests.rs"]
mod wake_tests;
