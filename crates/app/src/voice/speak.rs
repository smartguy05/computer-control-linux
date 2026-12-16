//! Spoken replies (streamed, so the first words play while the rest is generated).

use super::Voice;
use cc_core::config::VoiceMode;
use cc_core::traits::AudioClip;
use cc_ui::VoiceState;
use std::time::{Duration, Instant};

impl Voice {
    /// Speak a reply (pipeline mode). Does nothing in live mode or without a speaker.
    pub async fn speak(&self, text: &str) {
        let Some(speaker) = &self.speaker else { return };
        if !self.cfg.voice.speak_replies
            || self.cfg.voice.mode == VoiceMode::Off
            || self.live_active()
            || text.trim().is_empty()
        {
            return;
        }
        let text = cc_audio::tts::speakable(text);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let play = async {
            let mut started = false;
            while let Some(clip) = rx.recv().await {
                if !started {
                    self.state(VoiceState::Speaking);
                    started = true;
                }
                speaker.play(&clip);
            }
            started
        };
        let (result, started) = tokio::join!(self.tts.stream(&text, tx), play);
        if let Err(e) = result {
            tracing::warn!("text to speech failed: {e}");
        }
        if started {
            speaker.wait().await;
            self.state(self.rest_state());
        }
        self.open_follow_up();
    }

    /// After a reply, accept a follow-up without the wake word for a few seconds.
    fn open_follow_up(&self) {
        if self.cfg.voice.wake && self.cfg.voice.follow_up_ms > 0 {
            let until = Instant::now() + Duration::from_millis(self.cfg.voice.follow_up_ms.into());
            *self.follow_up_until.lock().unwrap() = Some(until);
        }
    }

    pub(super) fn chime(&self, clip: AudioClip) {
        if let Some(s) = &self.speaker {
            s.play(&clip);
        }
    }

    pub(super) fn is_speaking(&self) -> bool {
        self.speaker.as_ref().is_some_and(|s| s.is_playing())
    }

    pub(super) fn interrupt_speech(&self) {
        if let Some(s) = &self.speaker {
            s.interrupt();
        }
    }
}
