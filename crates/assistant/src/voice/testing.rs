//! A voice whose lines are really taken from its queue and synthesized, with
//! nothing to hear: no device is opened. For tests of what is said and when.

use super::Voice;
use async_trait::async_trait;
use cc_audio::Speaker;
use cc_core::config::{Config, VoiceMode};
use cc_core::traits::{AudioClip, TextToSpeech};
use std::sync::{Arc, Mutex};

/// What was synthesized, piece by piece, in order.
#[derive(Default)]
pub(crate) struct Spoken(Mutex<Vec<String>>);

impl Spoken {
    pub fn lines(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl TextToSpeech for Spoken {
    async fn synthesize(&self, text: &str) -> cc_core::Result<AudioClip> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(AudioClip {
            samples: Vec::new(),
            sample_rate: 16_000,
        })
    }
}

/// A pipeline voice on [`Speaker::silent`], and what it says.
pub(crate) fn aloud() -> (Arc<Voice>, Arc<Spoken>) {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.output_device = "no such speaker (test)".into();
    let ui = async_channel::unbounded().0;
    let mut voice = Voice::new(&cfg, ui, Arc::new(crate::NoSecrets));
    let spoken = Arc::new(Spoken::default());
    let me = Arc::get_mut(&mut voice).unwrap();
    me.speaker = Some(Speaker::silent());
    me.tts = spoken.clone();
    (voice, spoken)
}
