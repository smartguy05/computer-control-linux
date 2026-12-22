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
use cc_audio::stt::WhisperCli;
use cc_core::CoreError;
use cc_core::config::{Config, ProviderKind, SttEngine, expand_home};
use cc_core::traits::{AudioClip, SpeechToText};
use cc_providers::openai::Transcriptions;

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
    let mut plan = Vec::with_capacity(2);
    if cfg.voice.stt == SttEngine::OpenAi && has_openai_key {
        plan.push(Ear::OpenAi);
    }
    plan.push(Ear::Whisper);
    plan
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
    match (stt, whisper_ready, has_openai_key) {
        (_, true, true) | (SttEngine::Whisper, true, false) => Health::Ready,
        (SttEngine::OpenAi, true, false) | (SttEngine::OpenAi, false, true) => Health::Warn,
        (_, false, _) => Health::Fail,
    }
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
        let mut first: Option<CoreError> = None;
        for (ear, engine) in &self.0 {
            match engine.transcribe(clip).await {
                Ok(text) => {
                    if first.is_some() {
                        tracing::info!("speech to text: {ear:?} heard it instead");
                    }
                    return Ok(text);
                }
                Err(e) => {
                    tracing::warn!("speech to text: {ear:?} failed ({e})");
                    first.get_or_insert(e);
                }
            }
        }
        Err(first.unwrap_or_else(|| CoreError::Audio("no speech-to-text engine".into())))
    }
}

/// The chain for `cfg` ([`plan`]), with the OpenAI key from `secrets` and
/// `hint` (the wake word) for every engine. Warns once when `stt = "openai"`
/// has no key.
pub fn engines(cfg: &Config, secrets: &dyn Secrets, hint: Option<String>) -> Fallback {
    let key = secrets.get(ProviderKind::OpenAi);
    if cfg.voice.stt == SttEngine::OpenAi && key.is_none() {
        tracing::warn!(
            "voice.stt = openai needs `{}`; using local whisper",
            cc_core::app::current().command("key set openai")
        );
    }
    // The cloud hears in the language local whisper is set up for.
    let language = whisper(cfg).language;
    let chain = plan(cfg, key.is_some())
        .into_iter()
        .map(|ear| -> (Ear, Box<dyn SpeechToText>) {
            match ear {
                Ear::OpenAi => {
                    let cloud = Transcriptions::new(
                        key.clone().unwrap_or_default(),
                        &cfg.voice.stt_model,
                        None,
                    )
                    .with_language(&language)
                    .with_hint(hint.clone());
                    (ear, Box::new(cloud))
                }
                Ear::Whisper => (ear, Box::new(whisper(cfg).with_prompt(hint.clone()))),
            }
        })
        .collect();
    Fallback::new(chain)
}

/// The wake word double check: unprompted local whisper, only with
/// `voice.wake` and `voice.wake_verify`. Never the cloud.
pub fn wake_verifier(cfg: &Config) -> Option<Fallback> {
    (cfg.voice.wake && cfg.voice.wake_verify)
        .then(|| Fallback::new(vec![(Ear::Whisper, Box::new(whisper(cfg)))]))
}

/// Local whisper as `cfg` sets it up, unprompted.
fn whisper(cfg: &Config) -> WhisperCli {
    WhisperCli::new(
        cfg.voice.whisper_bin.clone(),
        expand_home(&cfg.voice.whisper_model),
    )
}

#[cfg(test)]
#[path = "stt_tests.rs"]
mod tests;
