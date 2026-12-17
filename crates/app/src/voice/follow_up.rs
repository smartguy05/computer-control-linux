//! The follow-up window: after a reply, speech needs no wake word, but each thing
//! heard is first checked ("was that said to me?"), so thinking aloud does nothing.

use super::{Voice, gate, intent};
use cc_audio::record_utterance;
use cc_core::traits::ChatModel;
use cc_core::workers::Coordinator;
use cc_ui::{UiEvent, VoiceState};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

impl Voice {
    /// Take what the user just started saying in the follow-up window. Submits it
    /// if it was meant for the assistant; otherwise the window stays open (it is
    /// not extended) and nothing is said or played.
    pub(super) async fn follow_up(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        coordinator: &Coordinator,
        model: &dyn ChatModel,
    ) {
        self.state(VoiceState::Listening);
        let result = async {
            let mut clip = record_utterance(rx, self.vad_config(), Duration::from_secs(2)).await?;
            if !prefix.is_empty() {
                let mut samples = prefix;
                samples.extend(clip.samples);
                clip.samples = samples;
            }
            self.state(VoiceState::Thinking);
            self.stt.transcribe(&clip).await
        }
        .await;
        let heard = match result {
            Ok(t) => t,
            Err(e) => {
                // Usually no speech after all (a cough set the VAD off).
                tracing::debug!("follow-up: nothing usable ({e})");
                self.state(self.rest_state());
                return;
            }
        };
        if gate::is_noise(&heard) {
            self.state(self.rest_state());
            return;
        }
        let named = self
            .wake_phrase
            .as_deref()
            .and_then(|p| gate::addressed_by_name(&heard, p));
        let text = match named {
            Some(rest) if gate::is_noise(&rest) => {
                self.state(self.rest_state());
                return;
            }
            Some(rest) => rest,
            None => {
                let last = self.last_exchange.lock().unwrap().clone();
                let wait = Duration::from_millis(self.cfg.voice.follow_up_check_ms.into());
                if !intent::addressed(model, &last, &heard, wait).await {
                    tracing::info!("hands-free: follow-up not for me: {:?}", heard.trim());
                    self.state(self.rest_state());
                    return;
                }
                heard.trim().to_string()
            }
        };
        tracing::info!("hands-free: follow-up");
        *self.follow_up_until.lock().unwrap() = None;
        self.state(self.rest_state());
        self.last_exchange.lock().unwrap().0 = text.clone();
        let _ = self.ui.send(UiEvent::UserSaid(text.clone())).await;
        coordinator.submit(&text);
    }
}
