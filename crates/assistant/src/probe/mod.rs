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
//! [`kit`] builds the engines the config uses; [`run`] runs them all in order,
//! whisper's cold run first.

use crate::secrets::Secrets;
use cc_core::config::Config;
use cc_core::traits::StepRequest;
use cc_core::traits::{AudioClip, ChatModel, Desktop, SpeechToText, TextToSpeech};
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Screenshots [`screenshot`] takes after its warm-up.
pub const SHOTS: usize = 3;

/// Longest one probe may take before it counts as failed.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(90);

/// The fixed sentence the voice probe says (never played).
const SENTENCE: &str = "This is a short test of the reply voice.";

type Parts = Vec<(&'static str, Duration)>;

/// `f`'s result as a probe called `name`, failing after [`PROBE_TIMEOUT`].
async fn probe(name: impl Into<String>, f: impl Future<Output = cc_core::Result<Parts>>) -> Probe {
    let result = match tokio::time::timeout(PROBE_TIMEOUT, f).await {
        Ok(Ok(parts)) => Ok(parts),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!("no answer in {} s", PROBE_TIMEOUT.as_secs())),
    };
    Probe {
        name: name.into(),
        result,
    }
}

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
        match &self.result {
            Ok(parts) => {
                let parts: Vec<String> = parts
                    .iter()
                    .map(|(n, d)| format!("{n} {} ms", d.as_millis()))
                    .collect();
                format!("{}: {}", self.name, parts.join(", "))
            }
            Err(e) => format!("{}: failed ({e})", self.name),
        }
    }
}

/// A short synthetic clip in whisper's format (16 kHz mono, about 3 s of
/// speech-like sound), built in so no recording or file is needed. Never his
/// voice, never played.
pub fn sample_clip() -> AudioClip {
    const RATE: u32 = 16_000;
    let n = RATE as usize * 3;
    let samples = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            // A voice-like pitch with harmonics, in syllables (four a second).
            let f0 = 140.0 + 20.0 * (std::f32::consts::TAU * 0.5 * t).sin();
            let wave: f32 = (1..=4)
                .map(|h| (std::f32::consts::TAU * f0 * h as f32 * t).sin() / h as f32)
                .sum();
            let syllable = (std::f32::consts::PI * 4.0 * t).sin().abs();
            let envelope = 0.35 + 0.65 * syllable;
            (wave * envelope * 7000.0).clamp(-32_000.0, 32_000.0) as i16
        })
        .collect();
    AudioClip {
        samples,
        sample_rate: RATE,
    }
}

/// Time one speech-to-text engine on `clip`: `stt <label>`, part `total`.
pub async fn transcribe(label: &str, stt: &dyn SpeechToText, clip: &AudioClip) -> Probe {
    probe(format!("stt {label}"), async {
        let started = Instant::now();
        stt.transcribe(clip).await?;
        Ok(vec![("total", started.elapsed())])
    })
    .await
}

/// Local whisper on `clip` twice: parts `cold` and `warm`.
pub async fn whisper(stt: &dyn SpeechToText, clip: &AudioClip) -> Probe {
    probe("whisper", async {
        let started = Instant::now();
        stt.transcribe(clip).await?;
        let cold = started.elapsed();
        let started = Instant::now();
        stt.transcribe(clip).await?;
        Ok(vec![("cold", cold), ("warm", started.elapsed())])
    })
    .await
}

/// One tiny fixed request, streamed: parts `first token` and `total`.
pub async fn model(model: &dyn ChatModel) -> Probe {
    probe("model", async {
        let mut request = StepRequest::text("Reply with the word OK.", "OK?");
        request.max_tokens = 16;
        request.json = false;
        let started = Instant::now();
        let mut first = None;
        model
            .complete_streaming(&request, &mut |_| {
                first.get_or_insert_with(|| started.elapsed());
            })
            .await?;
        let total = started.elapsed();
        Ok(vec![
            ("first token", first.unwrap_or(total)),
            ("total", total),
        ])
    })
    .await
}

/// The reply voice: `warm` (its connection: part `connect`), then one short
/// fixed sentence streamed (parts `first audio`, `total`), the audio dropped.
pub async fn voice(tts: &dyn TextToSpeech) -> Probe {
    probe("voice", async {
        let started = Instant::now();
        tts.warm().await?;
        let connect = started.elapsed();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let started = Instant::now();
        // The audio is only counted, never played.
        let first = async {
            let mut first = None;
            while rx.recv().await.is_some() {
                first.get_or_insert_with(|| started.elapsed());
            }
            first
        };
        let (said, first) = tokio::join!(tts.stream(SENTENCE, tx), first);
        said?;
        let total = started.elapsed();
        let first = first.ok_or_else(|| cc_core::CoreError::Audio("no audio came".into()))?;
        Ok(vec![
            ("connect", connect),
            ("first audio", first),
            ("total", total),
        ])
    })
    .await
}

/// `Desktop::warm_up` (part `warm up`), then [`SHOTS`] screenshots (parts
/// `median`, `worst`).
pub async fn screenshot(desktop: &dyn Desktop) -> Probe {
    probe("screenshot", async {
        let started = Instant::now();
        desktop.warm_up().await?;
        let warm = started.elapsed();
        let mut shots = Vec::with_capacity(SHOTS);
        for _ in 0..SHOTS {
            let started = Instant::now();
            desktop.screenshot().await?;
            shots.push(started.elapsed());
        }
        shots.sort();
        let (median, worst) = (shots[SHOTS / 2], shots[SHOTS - 1]);
        Ok(vec![
            ("warm up", warm),
            ("median", median),
            ("worst", worst),
        ])
    })
    .await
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
    use crate::voice::stt;
    let rate = cc_core::traits::SpeechRate::new(cfg.voice.speech_rate);
    Kit {
        stt: stt::each_engine(cfg, secrets, None)
            .into_iter()
            .map(|(ear, engine)| (ear.label(), engine))
            .collect(),
        whisper: Some(stt::local_whisper(cfg)),
        model,
        voice: Some(Box::new(cc_audio::tts::Fallback(
            crate::voice::tts_engines(cfg, secrets, &rate),
        ))),
        desktop,
    }
}

/// Every probe in `kit`, in order: whisper cold and warm first (before any
/// other run loads its model file, so `cold` is the load from disk the first
/// command after a start pays), speech to text per engine, the model, the
/// voice, the screenshot. One failing never stops the rest. `cold` is only
/// as cold as the OS file cache: a run soon after another one, or after the
/// assistant used whisper, finds the model file cached.
pub async fn run(kit: Kit) -> Vec<Probe> {
    let clip = sample_clip();
    let mut probes = Vec::new();
    if let Some(w) = &kit.whisper {
        probes.push(whisper(w.as_ref(), &clip).await);
    }
    for (label, engine) in &kit.stt {
        probes.push(transcribe(label, engine.as_ref(), &clip).await);
    }
    if let Some(m) = &kit.model {
        probes.push(model(m.as_ref()).await);
    }
    if let Some(v) = &kit.voice {
        probes.push(voice(v.as_ref()).await);
    }
    if let Some(d) = &kit.desktop {
        probes.push(screenshot(d.as_ref()).await);
    }
    probes
}
