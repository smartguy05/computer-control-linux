//! After the wake word: listening starts at once, and the local double check
//! ("does whisper hear the phrase in that moment?") runs beside the recording,
//! so it never delays the listening cue. The command is dropped silently only
//! when the check rejects it before it is submitted; a check that fails, or
//! has no verdict [`WAKE_CHECK_TIMEOUT`] after the detection, lets it through
//! (fails open, as before). Connections are warmed meanwhile, with nothing of
//! what he says (`warm`).

use super::listen::Heard;
use super::{Tone, Voice, gate};
use cc_core::traits::AudioClip;
use cc_core::workers::Coordinator;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Longest a command waits, from the detection, for the wake word double
/// check's verdict before it is submitted anyway (fails open, as a failed check
/// does).
pub(super) const WAKE_CHECK_TIMEOUT: Duration = Duration::from_millis(2500);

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

    /// After a wake word detection scoring `score`: start listening at once
    /// (warming the connections), record and transcribe the command while the
    /// double check (`wake_confirmed`) runs beside it, and submit it unless the
    /// check rejected it first; a check still running waits at most until
    /// [`WAKE_CHECK_TIMEOUT`] after the detection. A rejected command is
    /// dropped silently. Returns whether a command was submitted.
    pub(super) async fn wake_command(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        heard: AudioClip,
        phrase: &str,
        score: f32,
        coordinator: &Coordinator,
    ) -> bool {
        let detected = Instant::now();
        self.clock.wake_heard(detected);
        self.warm();
        let checked =
            self.verifier.is_some() && !gate::confident(score, self.cfg.voice.wake_threshold);
        if !checked {
            self.wake_accepted(score);
        }
        let wait = Duration::from_secs(6);
        let record = self.record_command(rx, prefix, wait, Some(phrase), true);
        tokio::pin!(record);
        let deadline = tokio::time::Instant::from_std(detected + WAKE_CHECK_TIMEOUT);
        let check = tokio::time::timeout_at(deadline, self.wake_confirmed(&heard, phrase, score));
        tokio::pin!(check);
        // A reply being spoken stops only once the check accepts the wake word,
        // as before: a look-alike never cuts it off.
        let mut pending = checked;
        let command: Heard = loop {
            tokio::select! {
                verdict = &mut check, if pending => {
                    if !self.verdict(verdict) {
                        return self.rejected();
                    }
                    pending = false;
                    self.wake_accepted(score);
                }
                command = &mut record => break command,
            }
        };
        if pending {
            if !self.verdict(check.await) {
                return self.rejected();
            }
            self.wake_accepted(score);
        }
        let submitted = self.take_command(command, coordinator).await;
        if !submitted {
            self.chime(Tone::Done);
        }
        submitted
    }

    /// The check's verdict; none in time lets the command through.
    fn verdict(&self, checked: Result<bool, tokio::time::error::Elapsed>) -> bool {
        checked.unwrap_or_else(|_| {
            tracing::info!("hands-free: the wake word check took too long; accepting it");
            true
        })
    }

    /// A look-alike: nothing said, played or submitted.
    fn rejected(&self) -> bool {
        self.clock.dropped();
        self.state(self.rest_state());
        false
    }
}

#[cfg(test)]
#[path = "wake_tests.rs"]
mod wake_tests;
