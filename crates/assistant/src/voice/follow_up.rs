//! The follow-up window: after a request is done (with or without a spoken reply), speech needs no wake word, but each thing
//! heard is first checked ("was that said to me?"), so thinking aloud does nothing.

use super::{Voice, gate, intent};
use crate::{UiEvent, VoiceState};
use cc_audio::record_utterance;
use cc_core::config::VoiceMode;
use cc_core::traits::ChatModel;
use cc_core::workers::Coordinator;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Stands in for the reply in the "was that for me?" check after a silent finish.
const DID_IT: &str = "(It did what was asked, without saying anything.)";

impl Voice {
    /// A request is done: speak the reply if there is one to speak, and listen for a
    /// follow-up either way. Opening a file or a tab says nothing, but the user is as
    /// likely to go on from there as from an answer.
    pub async fn finish(&self, reply: &str) {
        let generation = self.speech.load(Ordering::SeqCst);
        self.finish_at(reply, generation).await;
    }

    /// [`finish`](Self::finish), decided on when `speech` was `generation`.
    pub(super) async fn finish_at(&self, reply: &str, generation: u64) {
        if self.speech.load(Ordering::SeqCst) != generation {
            return;
        }
        if self.speaks() && !reply.trim().is_empty() {
            self.say_at(reply, true, None, generation).await;
        } else {
            // No speaker: the line is still what would have been said.
            self.line_said(reply);
            if !reply.trim().is_empty() {
                self.remember_reply(reply);
            }
            self.finish_quietly(reply, generation).await;
        }
    }

    async fn finish_quietly(&self, reply: &str, generation: u64) {
        if self.cfg.voice.mode != VoiceMode::Pipeline || self.live_active() {
            return;
        }
        // As in `say`: let a narration end first, and do nothing if the user stopped it.
        let _turn = self.queue.lock().await;
        if self.speech.load(Ordering::SeqCst) != generation {
            return;
        }
        // The user is already giving the next command: that one opens its own window.
        if matches!(
            *self.shown.lock().unwrap(),
            VoiceState::Listening | VoiceState::Thinking
        ) {
            return;
        }
        let reply = match reply.trim() {
            "" => DID_IT,
            text => text,
        };
        self.last_exchange.lock().unwrap().1 = reply.to_string();
        self.open_follow_up();
        self.state(self.rest_state());
    }

    /// Accept a follow-up without the wake word for `voice.follow_up_ms`.
    pub(super) fn open_follow_up(&self) {
        if self.cfg.voice.wake && self.cfg.voice.follow_up_ms > 0 {
            let until = Instant::now() + Duration::from_millis(self.cfg.voice.follow_up_ms.into());
            *self.follow_up_until.lock().unwrap() = Some(until);
        }
    }

    /// Take what the user just started saying in the follow-up window. Submits it
    /// if it was meant for the assistant; otherwise the window stays open (it is
    /// not extended) and nothing is said or played. A Stop ends it at once.
    pub(super) async fn follow_up(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        coordinator: &Coordinator,
        model: &dyn ChatModel,
    ) {
        self.until_stopped(self.follow_up_now(rx, prefix, coordinator, model))
            .await;
    }

    /// [`follow_up`](Self::follow_up) without a Stop.
    async fn follow_up_now(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        coordinator: &Coordinator,
        model: &dyn ChatModel,
    ) {
        self.clock.dropped();
        self.state(VoiceState::Listening);
        // Our lines wait while he is heard (`hold.rs`); one that begins
        // anyway would be in the clip, so then nothing is taken.
        let hearing = self.hearing_him(self.command_hold());
        let seen = self.lines_begun();
        let result = async {
            let mut clip = record_utterance(rx, self.vad_config(), Duration::from_secs(2)).await?;
            self.clock.speech_ended(Instant::now());
            if !prefix.is_empty() {
                let mut samples = prefix;
                samples.extend(clip.samples);
                clip.samples = samples;
            }
            self.hear(rx, clip).await
        };
        let result = tokio::select! {
            result = result => Some(result),
            () = self.until_new_line(seen) => None,
        };
        drop(hearing);
        let heard = match result {
            None => {
                tracing::info!(
                    "hands-free: the assistant began speaking in his follow-up; not taken"
                );
                self.clock.dropped();
                self.state(self.rest_state());
                return;
            }
            Some(Ok(t)) => t,
            Some(Err(e)) => {
                // Usually no speech after all (a cough set the VAD off).
                tracing::debug!("follow-up: nothing usable ({e})");
                self.clock.dropped();
                self.state(self.rest_state());
                return;
            }
        };
        if gate::is_noise(&heard) {
            self.clock.dropped();
            self.state(self.rest_state());
            return;
        }
        let named = self
            .wake_phrase
            .as_deref()
            .and_then(|p| gate::addressed_by_name(&heard, p));
        let text = match named {
            Some(rest) if gate::is_noise(&rest) => {
                self.clock.dropped();
                self.state(self.rest_state());
                return;
            }
            Some(rest) => rest,
            // "Stop that", "do that here", a yes to our question: his.
            None if self.is_control(&heard) => {
                tracing::info!("hands-free: a control phrase; no follow-up check");
                heard.trim().to_string()
            }
            None => {
                let last = self.last_exchange.lock().unwrap().clone();
                let wait = Duration::from_millis(self.cfg.voice.follow_up_check_ms.into());
                let started = std::time::Instant::now();
                let addressed = intent::addressed(model, &last, &heard, wait).await;
                let took = started.elapsed();
                tracing::info!("voice timing: follow-up check {} ms", took.as_millis());
                self.clock.follow_up_checked(took);
                if !addressed {
                    // What was overheard is his (or someone's) words: never at INFO.
                    tracing::info!("hands-free: follow-up not for me");
                    tracing::debug!("hands-free: follow-up not for me: {:?}", heard.trim());
                    self.clock.dropped();
                    self.state(self.rest_state());
                    return;
                }
                heard.trim().to_string()
            }
        };
        self.unless_stopped(|| {
            tracing::info!("hands-free: follow-up");
            self.chime(super::Tone::Heard);
            *self.follow_up_until.lock().unwrap() = None;
            self.state(self.rest_state());
            self.last_exchange.lock().unwrap().0 = text.clone();
            let _ = self.ui.try_send(UiEvent::UserSaid(text.clone()));
            self.submit_timed(&text, coordinator);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::config::Config;
    use std::sync::Arc;

    /// Hands-free voice without a speaker, so nothing plays and no device is needed.
    fn voice(change: impl FnOnce(&mut Config)) -> Arc<Voice> {
        let mut cfg = Config::default();
        cfg.voice.mode = VoiceMode::Pipeline;
        cfg.voice.wake = true;
        cfg.voice.output_device = "no such speaker (test)".into();
        change(&mut cfg);
        Voice::new(
            &cfg,
            async_channel::unbounded().0,
            Arc::new(crate::NoSecrets),
        )
    }

    fn open(v: &Voice) -> bool {
        v.follow_up_until.lock().unwrap().is_some()
    }

    #[tokio::test]
    async fn a_silent_finish_keeps_listening() {
        let v = voice(|_| {});
        v.last_exchange.lock().unwrap().1 = "an older reply".into();
        v.finish("").await;
        assert!(open(&v));
        assert_eq!(v.last_exchange.lock().unwrap().1, DID_IT);
    }

    #[tokio::test]
    async fn a_reply_that_is_only_shown_keeps_listening() {
        let v = voice(|c| c.voice.speak_replies = false);
        v.finish("It is 3 PM.").await;
        assert!(open(&v));
        assert_eq!(v.last_exchange.lock().unwrap().1, "It is 3 PM.");
    }

    #[tokio::test]
    async fn no_window_when_hands_free_or_follow_ups_are_off() {
        for v in [
            voice(|c| c.voice.wake = false),
            voice(|c| c.voice.follow_up_ms = 0),
            voice(|c| c.voice.mode = VoiceMode::Live),
        ] {
            v.finish("").await;
            assert!(!open(&v));
        }
    }

    #[tokio::test]
    async fn a_command_being_recorded_is_left_alone() {
        let v = voice(|_| {});
        v.state(VoiceState::Listening);
        v.finish("").await;
        assert!(!open(&v));
        assert_eq!(*v.shown.lock().unwrap(), VoiceState::Listening);
    }

    #[tokio::test]
    async fn stop_while_waiting_for_a_narration_wins() {
        let v = voice(|_| {});
        let narration = v.queue.lock().await;
        let finishing = tokio::spawn({
            let v = v.clone();
            async move { v.finish("").await }
        });
        tokio::task::yield_now().await;
        v.stop();
        drop(narration);
        finishing.await.unwrap();
        assert!(!open(&v));
    }
}
