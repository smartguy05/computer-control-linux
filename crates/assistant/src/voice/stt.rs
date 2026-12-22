//! Which speech-to-text engines are tried, in order (`Fallback`), as the reply
//! voices are (`engines.rs`): OpenAI's transcription API when `voice.stt =
//! "openai"` and a key exists, then local whisper for that clip when the cloud
//! is offline, slow or fails. Without the cloud, whisper alone, as always.
//!
//! The wake word double check ([`wake_verifier`]) is local whisper only, whatever
//! `voice.stt` says: audio from a mere detection is never sent anywhere. Every
//! path that uses the chain (a command, a follow-up, a spoken approval) starts
//! after the user has started talking to the assistant.
//!
//! [`health`] is what `doctor` makes of it on every platform.

use crate::secrets::Secrets;
use async_trait::async_trait;
use cc_core::config::{Config, SttEngine};
use cc_core::traits::{AudioClip, SpeechToText};

/// One speech-to-text engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ear {
    /// OpenAI's transcription API (`voice.stt = "openai"` with a key).
    OpenAi,
    /// Local whisper.cpp (`voice.whisper_bin`, `voice.whisper_model`).
    Whisper,
}

/// The engines for `cfg`, in the order they are tried.
pub fn plan(cfg: &Config, has_openai_key: bool) -> Vec<Ear> {
    let _ = (cfg, has_openai_key);
    todo!("stt::plan")
}

/// What `doctor` reports for speech to text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    /// Works, with an offline fallback where one applies.
    Ready,
    /// Works, but something is missing: under `stt = "openai"`, no local whisper
    /// (no offline fallback, and no wake word double check), or no key (whisper
    /// is used instead).
    Warn,
    /// Nothing can turn speech into text.
    Fail,
}

/// `doctor`'s verdict: `whisper_ready` is the binary found and the model file
/// there; `has_openai_key` is the key the OpenAI voice uses.
pub fn health(stt: SttEngine, whisper_ready: bool, has_openai_key: bool) -> Health {
    let _ = (stt, whisper_ready, has_openai_key);
    todo!("stt::health")
}

/// Try engines in order until one hears the clip. A failure falls through to
/// the next engine silently (logged, never said to the user). When every one
/// fails, the error is the first one's: the engine the user chose, whose
/// reason is the honest one ("could not reach OpenAI", not "whisper model not
/// found" on a PC set up for the cloud).
pub struct Fallback(Vec<(Ear, Box<dyn SpeechToText>)>);

impl Fallback {
    pub fn new(engines: Vec<(Ear, Box<dyn SpeechToText>)>) -> Self {
        Self(engines)
    }

    /// The engines, in order.
    pub fn ears(&self) -> Vec<Ear> {
        self.0.iter().map(|(ear, _)| *ear).collect()
    }
}

#[async_trait]
impl SpeechToText for Fallback {
    async fn transcribe(&self, clip: &AudioClip) -> cc_core::Result<String> {
        let _ = clip;
        todo!("Fallback::transcribe")
    }
}

/// The chain for `cfg` ([`plan`]), with the OpenAI key from `secrets` and
/// `hint` (the wake word) for every engine. Warns once when `stt = "openai"`
/// has no key.
pub fn engines(cfg: &Config, secrets: &dyn Secrets, hint: Option<String>) -> Fallback {
    let _ = (cfg, secrets, hint);
    todo!("stt::engines")
}

/// The wake word double check: unprompted local whisper, only with
/// `voice.wake` and `voice.wake_verify`. Never the cloud.
pub fn wake_verifier(cfg: &Config) -> Option<Fallback> {
    let _ = cfg;
    todo!("stt::wake_verifier")
}

#[cfg(test)]
#[path = "stt_tests.rs"]
mod tests;
