//! The voice's side of carrying on after a cut-off (`carry_on.rs` decides):
//! a command that started a foreground turn opens the window, the turn's
//! events close it, and speech in it is recorded, heard and either joined to
//! the earlier words in place of the turn (`Coordinator::restart_foreground`,
//! refused once the turn planned a step that acts or answers) or, when the
//! turn acted meanwhile, given to it as a steering note; after its answer it
//! is dropped. No wake word and no "was that said to me?" check: he started
//! again within seconds, before anything was said or done. A spoken stop
//! stops the turn. Our own voice beginning during it (a reply, "Still
//! working on it.", a narration) drops what was recorded: on speakers it
//! would be in the clip. So while he is heard our lines wait to start, up to
//! `carry_on::HOLD` (`hold.rs`); only one that waited that long drops it.

use super::{Voice, carry_on, gate};
use crate::{UiEvent, VoiceState};
use carry_on::{Closed, Ending};
use cc_audio::record_utterance_noting;
use cc_core::AgentEvent;
use cc_core::action::risk::Risk;
use cc_core::session::{Answer, Supersede, interpret};
use cc_core::workers::Coordinator;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Longest the recording waits for the speech the gate saw starting.
const START: Duration = Duration::from_secs(2);

/// How often the recording looks whether our own voice began.
const SPEECH_POLL: Duration = Duration::from_millis(20);

impl Voice {
    /// One of the agents' events: the foreground turn acting, answering or
    /// ending closes the carry-on window ([`super::carry_on::closes`]).
    pub(crate) fn on_turn_event(&self, event: &AgentEvent) {
        self.carry.lock().unwrap().saw(event);
    }

    /// Whether speech starting now would carry on the last command.
    pub(super) fn carry_on_open(&self) -> bool {
        self.carry.lock().unwrap().is_open(Instant::now())
    }

    /// He started talking again just after his command was sent (`prefix`:
    /// the audio since speech began). Records and hears the rest; noise does
    /// nothing (the window goes on); otherwise as the module says. A Stop ends
    /// it at once.
    pub(super) async fn carry_on(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        coordinator: &Coordinator,
    ) {
        self.until_stopped(self.carry_on_now(rx, prefix, coordinator))
            .await;
    }

    /// [`carry_on`](Self::carry_on) without a Stop.
    async fn carry_on_now(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        coordinator: &Coordinator,
    ) {
        let began = Instant::now();
        // Held while he talks, unless the turn acts or answers meanwhile.
        self.carry.lock().unwrap().begin(began);
        // Our lines wait while he is heard (`hold.rs`), until this returns.
        let _hearing = self.hearing_him(carry_on::HOLD);
        // The first part's stamps went with its turn: these are the new part's.
        self.clock.dropped();
        self.clock.listening(began);
        self.state(VoiceState::Listening);
        let hearing = async {
            let learn = |ms, at| self.learn_pause(ms, at);
            let mut clip =
                record_utterance_noting(rx, self.vad_config(), START, |_, _, _| {}, learn).await?;
            self.clock.speech_ended(Instant::now());
            if !prefix.is_empty() {
                let mut samples = prefix;
                samples.extend(clip.samples);
                clip.samples = samples;
            }
            self.hear(rx, clip).await
        };
        let result = tokio::select! {
            result = hearing => Some(result),
            () = self.until_saying() => None,
        };
        let Some(result) = result else {
            // On speakers the clip would hold our own words: never taken.
            tracing::info!("hands-free: the assistant began speaking as he went on; not taken");
            self.carry.lock().unwrap().close(Closed::Over);
            self.clock.dropped();
            self.state(self.rest_state());
            return;
        };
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
        // "Do that here", "stop that download": about a task that runs by now, so
        // neither more of the command nor a stop of the turn.
        if self
            .unless_stopped(|| self.taken_as_order(&heard, coordinator))
            .unwrap_or(true)
        {
            self.carry.lock().unwrap().close(Closed::Over);
            return;
        }
        if interpret(&heard, Risk::Normal) == Answer::Stop {
            // "No, wait, stop": a stop, never joined to the command.
            tracing::info!("hands-free: he said stop as he went on; stopping the turn");
            self.carry.lock().unwrap().close(Closed::Over);
            self.clock.dropped();
            self.said_stop(coordinator);
            return;
        }
        let ending = self.carry.lock().unwrap().end(Instant::now());
        match ending {
            Ending::Join { earlier, ago } => {
                self.unless_stopped(|| self.rejoin(&earlier, &heard, ago, coordinator));
            }
            Ending::Steer => {
                self.unless_stopped(|| self.steer(&heard, coordinator));
            }
            Ending::Drop => {
                self.unless_stopped(|| self.not_taken(&heard, coordinator));
            }
        }
    }

    /// Send `earlier` + `heard` in place of the turn, if it still did nothing.
    fn rejoin(&self, earlier: &str, heard: &str, ago: Duration, coordinator: &Coordinator) {
        let joined = carry_on::join(earlier, heard);
        match coordinator.restart_foreground(&joined) {
            Supersede::Replaced => {}
            // It planned a step meanwhile (the event had not reached us yet).
            Supersede::Acted => return self.steer(heard, coordinator),
            Supersede::Answered => return self.not_taken(heard, coordinator),
        }
        tracing::info!(
            "hands-free: he went on {} ms after his command; sending it again, joined",
            ago.as_millis()
        );
        tracing::debug!("carry-on: {joined:?}");
        self.chime(super::Tone::Heard);
        self.last_exchange.lock().unwrap().0 = joined.clone();
        let _ = self.ui.try_send(UiEvent::UserSaid(joined.clone()));
        self.clock.carried_on(ago);
        let now = Instant::now();
        self.clock.submitted(now);
        // He may pause yet again.
        self.carry.lock().unwrap().carried(&joined, now);
    }

    /// The turn acted while he talked: what he said steers it (the usual
    /// mid-task note); nothing when it ended meanwhile.
    fn steer(&self, heard: &str, coordinator: &Coordinator) {
        self.clock.dropped();
        if !coordinator.note_foreground(heard) {
            return self.not_taken(heard, coordinator);
        }
        tracing::info!("hands-free: went on after the turn acted; a note for it");
        self.chime(super::Tone::Heard);
        let _ = self
            .ui
            .try_send(UiEvent::UserSaid(heard.trim().to_string()));
    }

    /// Submit `heard` like any request when the app acts on it by itself now
    /// (`control.rs`), the turn over or not. Within `unless_stopped`.
    fn taken_as_order(&self, heard: &str, coordinator: &Coordinator) -> bool {
        if !self.is_order(heard) {
            return false;
        }
        tracing::info!("hands-free: a control phrase as he went on");
        self.chime(super::Tone::Heard);
        let text = heard.trim().to_string();
        self.last_exchange.lock().unwrap().0 = text.clone();
        let _ = self.ui.try_send(UiEvent::UserSaid(text.clone()));
        self.submit_timed(&text, coordinator);
        true
    }

    /// Said without the wake word after the turn answered: dropped, unless it is
    /// about a task the turn began as it ended. Within `unless_stopped`.
    fn not_taken(&self, heard: &str, coordinator: &Coordinator) {
        if self.taken_as_order(heard, coordinator) {
            return;
        }
        tracing::info!(
            "hands-free: went on after the turn answered; not taken without the wake word"
        );
        self.clock.dropped();
    }

    /// Returns once a line of ours is being said (or made ready to say).
    pub(super) async fn until_saying(&self) {
        while !self.talking.load(Ordering::SeqCst) {
            tokio::time::sleep(SPEECH_POLL).await;
        }
    }
}

#[cfg(test)]
#[path = "carry_tests.rs"]
mod tests;
