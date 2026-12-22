//! Timing probes a platform binary runs for `doctor --timings`: no microphone,
//! no speaker, nothing played. Each probe returns numbers (and a fixed
//! failure note), so a binary can print them, compare runs or save them.
//!
//! - [`transcribe`]: a built-in synthetic clip ([`sample_clip`]) through one
//!   speech-to-text engine;
//! - [`whisper`]: local whisper twice, cold then warm;
//! - [`model`]: one tiny request: time to the first token and to the end;
//! - [`voice`]: the reply voice warmed (its connection), then one short fixed
//!   sentence to its first audio, the audio thrown away;
//! - [`screenshot`]: through the `Desktop` trait: warm-up, then a few shots.
//!
//! [`kit`] builds the engines the config uses; [`run`] runs them all in order.

use crate::secrets::Secrets;
use cc_core::config::Config;
use cc_core::traits::{AudioClip, ChatModel, Desktop, SpeechToText, TextToSpeech};
use std::sync::Arc;
use std::time::Duration;

/// Screenshots [`screenshot`] takes after its warm-up.
pub const SHOTS: usize = 3;

/// What one probe measured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// A fixed name: `stt openai`, `stt whisper`, `whisper`, `model`, `voice`,
    /// `screenshot`.
    pub name: String,
    /// Its parts in order (`first token`, `total`, …), or why it could not run.
    pub result: Result<Vec<(&'static str, Duration)>, String>,
}

impl Probe {
    /// One part's time, when it ran.
    pub fn part(&self, name: &str) -> Option<Duration> {
        self.result
            .as_ref()
            .ok()?
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, d)| *d)
    }

    /// `model: first token 900 ms, total 1200 ms`, or `voice: failed (…)`.
    pub fn line(&self) -> String {
        todo!("Probe::line")
    }
}

/// A short synthetic clip in whisper's format (16 kHz mono, about 3 s of
/// speech-like sound), built in so no recording or file is needed. Never his
/// voice, never played.
pub fn sample_clip() -> AudioClip {
    todo!("probe::sample_clip")
}

/// Time one speech-to-text engine on `clip`: `stt <label>`, part `total`.
pub async fn transcribe(label: &str, stt: &dyn SpeechToText, clip: &AudioClip) -> Probe {
    let _ = (label, stt, clip);
    todo!("probe::transcribe")
}

/// Local whisper on `clip` twice: parts `cold` and `warm`.
pub async fn whisper(stt: &dyn SpeechToText, clip: &AudioClip) -> Probe {
    let _ = (stt, clip);
    todo!("probe::whisper")
}

/// One tiny fixed request, streamed: parts `first token` and `total`.
pub async fn model(model: &dyn ChatModel) -> Probe {
    let _ = model;
    todo!("probe::model")
}

/// The reply voice: `warm` (its connection: part `connect`), then one short
/// fixed sentence streamed (parts `first audio`, `total`), the audio dropped.
pub async fn voice(tts: &dyn TextToSpeech) -> Probe {
    let _ = tts;
    todo!("probe::voice")
}

/// `Desktop::warm_up` (part `warm up`), then [`SHOTS`] screenshots (parts
/// `median`, `worst`).
pub async fn screenshot(desktop: &dyn Desktop) -> Probe {
    let _ = desktop;
    todo!("probe::screenshot")
}

/// What [`run`] probes.
pub struct Kit {
    /// The speech-to-text chain's engines, by label, in the config's order.
    pub stt: Vec<(&'static str, Box<dyn SpeechToText>)>,
    /// Local whisper (the fallback and the wake word check).
    pub whisper: Option<Box<dyn SpeechToText>>,
    pub model: Option<Arc<dyn ChatModel>>,
    /// The reply voice chain (its first engine is what is timed).
    pub voice: Option<Box<dyn TextToSpeech>>,
    pub desktop: Option<Arc<dyn Desktop>>,
}

/// The engines `cfg` uses, with keys from `secrets`; `model` and `desktop`
/// come from the binary (it builds them anyway).
pub fn kit(
    cfg: &Config,
    secrets: &dyn Secrets,
    model: Option<Arc<dyn ChatModel>>,
    desktop: Option<Arc<dyn Desktop>>,
) -> Kit {
    let _ = (cfg, secrets, model, desktop);
    todo!("probe::kit")
}

/// Every probe in `kit`, in order: speech to text per engine, whisper cold and
/// warm, the model, the voice, the screenshot. One failing never stops the rest.
pub async fn run(kit: Kit) -> Vec<Probe> {
    let _ = kit;
    todo!("probe::run")
}
