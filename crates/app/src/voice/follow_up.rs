//! The follow-up window: after a request is done (with or without a spoken reply), speech needs no wake word, but each thing
//! heard is first checked ("was that said to me?"), so thinking aloud does nothing.

use super::{Voice, gate, intent};
use cc_audio::{Vad, record_more, record_utterance};
use cc_core::config::VoiceMode;
use cc_core::traits::{AudioClip, ChatModel};
use cc_core::workers::Coordinator;
use cc_ui::{UiEvent, VoiceState};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Longest command taken in one go, in seconds.
const MAX_COMMAND_SECS: f32 = 120.0;

/// Most times a command is extended because the user went on talking.
const MAX_EXTRA: usize = 3;

/// Going on talking must be at least this loud, compared with the command so far:
/// the user at the microphone, not a video or people elsewhere in the room.
const SAME_SPEAKER: f32 = 0.5;

/// Stands in for the reply in the "was that for me?" check after a silent finish.
const DID_IT: &str = "(It did what was asked, without saying anything.)";

impl Voice {
    /// A request is done: speak the reply if there is one to speak, and listen for a
    /// follow-up either way. Opening a file or a tab says nothing, but the user is as
    /// likely to go on from there as from an answer.
    pub async fn finish(&self, reply: &str) {
        if self.speaks() && !reply.trim().is_empty() {
            self.speak(reply).await;
        } else {
            self.finish_quietly(reply).await;
        }
    }

    async fn finish_quietly(&self, reply: &str) {
        if self.cfg.voice.mode != VoiceMode::Pipeline || self.live_active() {
            return;
        }
        // As in `say`: let a narration end first, and do nothing if the user stopped it.
        let generation = self.speech.load(Ordering::SeqCst);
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

    /// Turn a recording into text. Transcribing takes a moment, and the audio keeps
    /// queueing meanwhile: if the user went on talking ("…to Japan. Oh, and in
    /// April"), that is recorded too and the whole thing is transcribed again.
    pub(super) async fn hear(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        mut clip: AudioClip,
    ) -> cc_core::Result<String> {
        let mut vad = self.vad_config();
        let level = Vad::speech_level(&clip.samples, clip.sample_rate);
        vad.min_rms = vad.min_rms.max(level * SAME_SPEAKER);
        for extra in 0.. {
            self.state(VoiceState::Thinking);
            let text = self.stt.transcribe(&clip).await?;
            if extra == MAX_EXTRA || clip.seconds() >= MAX_COMMAND_SECS {
                return Ok(text);
            }
            let resumed = || self.state(VoiceState::Listening);
            match record_more(rx, vad, resumed).await {
                Some(more) => {
                    tracing::info!("hands-free: the user went on talking");
                    clip.samples.extend(more);
                }
                None => return Ok(text),
            }
        }
        unreachable!("the loop returns")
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
            self.hear(rx, clip).await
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
                let started = std::time::Instant::now();
                let addressed = intent::addressed(model, &last, &heard, wait).await;
                tracing::info!(
                    "voice timing: follow-up check {} ms",
                    started.elapsed().as_millis()
                );
                if !addressed {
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
        Voice::new(&cfg, async_channel::unbounded().0)
    }

    /// Hears one more word in every recording it is given: "one", "one two", …
    struct Counting(std::sync::atomic::AtomicUsize);

    #[async_trait::async_trait]
    impl cc_core::traits::SpeechToText for Counting {
        async fn transcribe(&self, clip: &AudioClip) -> cc_core::Result<String> {
            let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
            Ok(format!("pass {n}, {:.1} s", clip.seconds()))
        }
    }

    #[tokio::test]
    async fn talking_on_during_transcription_is_part_of_the_command() {
        let mut v = voice(|_| {});
        Arc::get_mut(&mut v).unwrap().stt = Arc::new(Counting(Default::default()));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let loud: Vec<i16> = (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect();
        // Queued while the first part was transcribed: a pause, a second of speech, quiet.
        for chunk in vec![vec![0; 320]; 10] {
            tx.send(chunk).unwrap();
        }
        for _ in 0..50 {
            tx.send(loud.clone()).unwrap();
        }
        for chunk in vec![vec![0; 320]; 100] {
            tx.send(chunk).unwrap();
        }
        let first = AudioClip {
            samples: loud.repeat(50),
            sample_rate: 16_000,
        };
        let text = v.hear(&mut rx, first).await.unwrap();
        // Transcribed twice, the second time with both parts (1 s + over 2 s).
        assert!(text.starts_with("pass 2"), "{text}");
        let secs: f32 = text
            .split(", ")
            .nth(1)
            .unwrap()
            .trim_end_matches(" s")
            .parse()
            .unwrap();
        assert!(secs > 2.5, "{text}");
    }

    #[tokio::test]
    async fn quieter_talk_in_the_room_is_not_the_user_going_on() {
        let mut v = voice(|_| {});
        Arc::get_mut(&mut v).unwrap().stt = Arc::new(Counting(Default::default()));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let at = |amp: i16| -> Vec<i16> {
            (0..320)
                .map(|i| if i % 2 == 0 { amp } else { -amp })
                .collect()
        };
        // A video a third as loud as the user, talking without a break.
        for _ in 0..200 {
            tx.send(at(3000)).unwrap();
        }
        let first = AudioClip {
            samples: at(9000).repeat(50),
            sample_rate: 16_000,
        };
        let text = v.hear(&mut rx, first).await.unwrap();
        assert!(text.starts_with("pass 1"), "{text}");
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
