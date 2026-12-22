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
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One speech-to-text engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ear {
    /// OpenAI's transcription API (`voice.stt = "openai"` with a key).
    OpenAi,
    /// Local whisper.cpp (`voice.whisper_bin`, `voice.whisper_model`).
    Whisper,
}

impl Ear {
    /// The engine's name in timing lines and probes: `"openai"`, `"whisper"`.
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Whisper => "whisper",
        }
    }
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

/// How long an engine that failed is tried last instead of first: a network
/// that drops packets silently costs its timeout once, not on every clip and
/// every round of one request, and the cloud is probed again after it.
pub const REST: Duration = Duration::from_secs(45);

/// Try engines in order until one hears the clip. A failure falls through to
/// the next engine silently (logged, never said to the user), and the engine
/// that failed rests for [`REST`]: tried after the others, never dropped (with
/// no whisper installed the cloud is still the one chance). An answer ends its
/// rest. When every one fails, the error is the first one's in the chain's
/// order: the engine the user chose, whose reason is the honest one ("could
/// not reach OpenAI", not "whisper model not found" on a PC set up for the
/// cloud).
pub struct Fallback {
    engines: Vec<(Ear, Box<dyn SpeechToText>)>,
    rest: Duration,
    /// Per engine: resting until then.
    resting: Mutex<Vec<Option<Instant>>>,
}

impl Fallback {
    pub fn new(engines: Vec<(Ear, Box<dyn SpeechToText>)>) -> Self {
        let resting = Mutex::new(vec![None; engines.len()]);
        Self {
            engines,
            rest: REST,
            resting,
        }
    }

    /// Replace [`REST`] (tests).
    pub fn with_rest(mut self, rest: Duration) -> Self {
        self.rest = rest;
        self
    }

    /// The engines, in order.
    pub fn ears(&self) -> Vec<Ear> {
        self.engines.iter().map(|(ear, _)| *ear).collect()
    }

    /// The engines' indices for this clip: those not resting, then those resting.
    fn order(&self) -> Vec<usize> {
        let now = Instant::now();
        let resting = self.resting.lock().unwrap_or_else(|e| e.into_inner());
        let rests = |i: &usize| resting[*i].is_some_and(|until| until > now);
        let (mut order, behind): (Vec<usize>, Vec<usize>) =
            (0..self.engines.len()).partition(|i| !rests(i));
        order.extend(behind);
        order
    }

    fn note(&self, index: usize, failed: bool) {
        let until = failed.then(|| Instant::now() + self.rest);
        self.resting.lock().unwrap_or_else(|e| e.into_inner())[index] = until;
    }
}

#[async_trait]
impl SpeechToText for Fallback {
    async fn transcribe(&self, clip: &AudioClip) -> cc_core::Result<String> {
        Ok(self.transcribe_by(clip).await?.0)
    }

    /// The text and [`Ear::label`] of the engine that heard it. Logs each
    /// engine's time (`voice timing: speech to text openai 620 ms (clip 2.4 s)`).
    async fn transcribe_by(&self, clip: &AudioClip) -> cc_core::Result<(String, &'static str)> {
        let mut first: Option<(usize, CoreError)> = None;
        for index in self.order() {
            let (ear, engine) = &self.engines[index];
            let started = Instant::now();
            let heard = engine.transcribe(clip).await;
            tracing::info!(
                "voice timing: speech to text {} {} ms (clip {:.1} s)",
                ear.label(),
                started.elapsed().as_millis(),
                clip.seconds()
            );
            match heard {
                Ok(text) => {
                    self.note(index, false);
                    if first.is_some() {
                        tracing::info!("speech to text: {ear:?} heard it instead");
                    }
                    return Ok((text, ear.label()));
                }
                Err(e) => {
                    tracing::warn!("speech to text: {ear:?} failed ({e})");
                    self.note(index, true);
                    if first.as_ref().is_none_or(|(i, _)| index < *i) {
                        first = Some((index, e));
                    }
                }
            }
        }
        Err(first
            .map(|(_, e)| e)
            .unwrap_or_else(|| CoreError::Audio("no speech-to-text engine".into())))
    }
}

/// The chain for `cfg` ([`plan`]), with the OpenAI key from `secrets` and
/// `hint` (the wake word) for every engine. Warns once when `stt = "openai"`
/// has no key.
pub fn engines(cfg: &Config, secrets: &dyn Secrets, hint: Option<String>) -> Fallback {
    Fallback::new(each_engine(cfg, secrets, hint))
}

/// The engines of [`engines`]' chain, one by one (the timing probes).
pub fn each_engine(
    cfg: &Config,
    secrets: &dyn Secrets,
    hint: Option<String>,
) -> Vec<(Ear, Box<dyn SpeechToText>)> {
    let key = secrets.get(ProviderKind::OpenAi);
    if cfg.voice.stt == SttEngine::OpenAi && key.is_none() {
        tracing::warn!(
            "voice.stt = openai needs `{}`; using local whisper",
            cc_core::app::current().command("key set openai")
        );
    }
    // The cloud hears in the language local whisper is set up for.
    let language = whisper(cfg).language;
    plan(cfg, key.is_some())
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
        .collect()
}

/// Local whisper, unprompted, as the wake word check runs it (the probes).
pub fn local_whisper(cfg: &Config) -> Box<dyn SpeechToText> {
    Box::new(whisper(cfg))
}

/// The wake word double check: unprompted local whisper, only with
/// `voice.wake` and `voice.wake_verify`. Never the cloud. Whisper itself, not
/// a [`Fallback`]: its time is logged as `voice timing: wake word check`, never
/// among the commands' `speech to text whisper` numbers.
pub fn wake_verifier(cfg: &Config) -> Option<WhisperCli> {
    (cfg.voice.wake && cfg.voice.wake_verify).then(|| whisper(cfg))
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
