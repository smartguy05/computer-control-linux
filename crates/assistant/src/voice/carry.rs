//! The voice's side of carrying on after a cut-off (`carry_on.rs` decides):
//! a command that started a foreground turn opens the window, the turn's
//! events close it, and speech in it is recorded, heard and either joined to
//! the earlier words in place of the turn (`Coordinator::restart_foreground`)
//! or, when the turn did something meanwhile, taken the usual way (a steering
//! note to the running turn). No wake word and no "was that said to me?"
//! check: he started again within seconds, before anything was said or done.

use super::listen::Heard;
use super::{Tone, Voice, carry_on, gate};
use crate::{UiEvent, VoiceState};
use cc_audio::record_utterance_noting;
use cc_core::AgentEvent;
use cc_core::workers::Coordinator;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Longest the recording waits for the speech the gate saw starting.
const START: Duration = Duration::from_secs(2);

impl Voice {
    /// One of the agents' events: the foreground turn acting, answering or
    /// ending closes the carry-on window ([`super::carry_on::closes`]).
    pub(crate) fn on_turn_event(&self, event: &AgentEvent) {
        if carry_on::closes(event) {
            self.carry.lock().unwrap().close();
        }
    }

    /// Whether speech starting now would carry on the last command.
    pub(super) fn carry_on_open(&self) -> bool {
        self.carry.lock().unwrap().is_open(Instant::now())
    }

    /// He started talking again just after his command was sent (`prefix`:
    /// the audio since speech began). Records and hears the rest; noise does
    /// nothing (the window goes on); otherwise the joined words replace the
    /// turn when the window held, else the new words are submitted as usual.
    pub(super) async fn carry_on(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        coordinator: &Coordinator,
    ) {
        let began = Instant::now();
        // Held while he talks, unless the turn acts or answers meanwhile.
        self.carry.lock().unwrap().begin(began);
        // The first part's stamps went with its turn: these are the new part's.
        self.clock.dropped();
        self.clock.listening(began);
        self.state(VoiceState::Listening);
        let result = async {
            let learn = |ms| self.learn_pause(ms);
            let mut clip =
                record_utterance_noting(rx, self.vad_config(), START, |_, _| {}, learn).await?;
            self.clock.speech_ended(Instant::now());
            if !prefix.is_empty() {
                let mut samples = prefix;
                samples.extend(clip.samples);
                clip.samples = samples;
            }
            self.hear(rx, clip).await
        }
        .await;
        let heard = match result {
            Ok(text) if !gate::is_noise(&text) => text,
            other => {
                // A cough or a chair: the turn goes on, and so does the window.
                if let Err(e) = other {
                    tracing::debug!("carry-on: nothing usable ({e})");
                }
                self.carry.lock().unwrap().release();
                self.clock.dropped();
                self.state(self.rest_state());
                return;
            }
        };
        self.state(self.rest_state());
        let Some((earlier, ago)) = self.carry.lock().unwrap().end(Instant::now()) else {
            // The turn acted or answered meanwhile: the usual path (a
            // steering note to it, or a new command after it).
            tracing::info!("hands-free: went on after the turn began; taken as usual");
            self.take_command(Heard::Text(heard), coordinator).await;
            return;
        };
        let joined = carry_on::join(&earlier, &heard);
        tracing::info!(
            "hands-free: he went on {} ms after his command; sending it again, joined",
            ago.as_millis()
        );
        tracing::debug!("carry-on: {joined:?}");
        self.chime(Tone::Heard);
        self.last_exchange.lock().unwrap().0 = joined.clone();
        let _ = self.ui.send(UiEvent::UserSaid(joined.clone())).await;
        self.clock.carried_on(ago);
        self.clock.submitted(Instant::now());
        coordinator.restart_foreground(&joined);
    }
}

#[cfg(test)]
#[path = "carry_tests.rs"]
mod tests;
