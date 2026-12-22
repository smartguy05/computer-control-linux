//! `doctor --timings`'s probes (`cc_assistant::probe`): numbers from fakes here,
//! never a device, never the network, nothing played.

use async_trait::async_trait;
use cc_assistant::Secrets;
use cc_assistant::probe::{self, Kit, Probe, SHOTS};
use cc_core::config::{Config, ProviderKind, SttEngine};
use cc_core::testing::{DesktopCall, MockDesktop, MockModel};
use cc_core::traits::{AudioClip, ChatModel, Desktop, SpeechToText, StepRequest, TextToSpeech};
use cc_core::{CoreError, Result};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Hears anything after `delay` (whisper's first run takes `cold` longer).
struct Slow {
    delay: Duration,
    cold: Duration,
    calls: AtomicUsize,
    fails: bool,
}

impl Slow {
    fn new(delay: u64) -> Self {
        Self {
            delay: ms(delay),
            cold: Duration::ZERO,
            calls: AtomicUsize::new(0),
            fails: false,
        }
    }
}

#[async_trait]
impl SpeechToText for Slow {
    async fn transcribe(&self, clip: &AudioClip) -> Result<String> {
        assert_eq!(clip.sample_rate, 16_000);
        let first = self.calls.fetch_add(1, Ordering::SeqCst) == 0;
        let extra = if first { self.cold } else { Duration::ZERO };
        tokio::time::sleep(self.delay + extra).await;
        if self.fails {
            return Err(CoreError::Audio("whisper model not found".into()));
        }
        Ok("okay".into())
    }
}

#[test]
fn the_sample_clip_is_short_speech_like_sound_in_whispers_format() {
    let clip = probe::sample_clip();
    assert_eq!(clip.sample_rate, 16_000);
    let secs = clip.seconds();
    assert!((2.0..=5.0).contains(&secs), "{secs}");
    let loud = clip
        .samples
        .iter()
        .filter(|s| s.unsigned_abs() > 1000)
        .count();
    assert!(loud > clip.samples.len() / 4, "not silence");
}

#[tokio::test]
async fn one_engine_is_timed() {
    let p = probe::transcribe("openai", &Slow::new(80), &probe::sample_clip()).await;
    assert_eq!(p.name, "stt openai");
    let total = p.part("total").unwrap();
    assert!(total >= ms(80) && total < ms(1000), "{p:?}");
}

#[tokio::test]
async fn a_failing_engine_says_so_and_has_no_numbers() {
    let mut stt = Slow::new(0);
    stt.fails = true;
    let p = probe::transcribe("whisper", &stt, &probe::sample_clip()).await;
    let e = p.result.clone().unwrap_err();
    assert!(e.contains("whisper model not found"), "{e}");
    assert!(p.line().starts_with("stt whisper: failed"), "{}", p.line());
}

#[tokio::test]
async fn whisper_is_timed_cold_then_warm() {
    let mut stt = Slow::new(50);
    stt.cold = ms(150);
    let p = probe::whisper(&stt, &probe::sample_clip()).await;
    assert_eq!(p.name, "whisper");
    assert_eq!(stt.calls.load(Ordering::SeqCst), 2);
    let (cold, warm) = (p.part("cold").unwrap(), p.part("warm").unwrap());
    assert!(cold >= ms(200) && warm >= ms(50) && warm < cold, "{p:?}");
}

/// Streams "O", then "K" after `gap`, after `first` ms; records the request.
struct Streamy {
    first: Duration,
    gap: Duration,
    asked: Mutex<Vec<StepRequest>>,
}

#[async_trait]
impl ChatModel for Streamy {
    fn name(&self) -> String {
        "test/streamy".into()
    }
    fn supports_vision(&self) -> bool {
        false
    }
    async fn complete(&self, _: &StepRequest) -> Result<String> {
        unreachable!("the probe streams")
    }
    async fn complete_streaming(
        &self,
        request: &StepRequest,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<String> {
        self.asked.lock().unwrap().push(request.clone());
        tokio::time::sleep(self.first).await;
        on_text("O");
        tokio::time::sleep(self.gap).await;
        on_text("K");
        Ok("OK".into())
    }
}

#[tokio::test]
async fn the_model_probe_is_one_tiny_request() {
    let m = Streamy {
        first: ms(100),
        gap: ms(150),
        asked: Mutex::new(Vec::new()),
    };
    let p = probe::model(&m).await;
    assert_eq!(p.name, "model");
    let first = p.part("first token").unwrap();
    let total = p.part("total").unwrap();
    assert!(first >= ms(100) && first < ms(250), "{p:?}");
    assert!(total >= ms(250), "{p:?}");
    let asked = m.asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    let r = &asked[0];
    assert!(r.image.is_none() && r.history.is_empty(), "nothing of his");
    assert!(r.system.len() + r.user.len() < 300, "tiny: {r:?}");
    assert!(r.max_tokens <= 32, "{}", r.max_tokens);
}

/// Warms in `connect`, then streams 3 clips, the first after `first`.
struct Voice {
    connect: Duration,
    first: Duration,
    warmed: AtomicUsize,
}

#[async_trait]
impl TextToSpeech for Voice {
    async fn synthesize(&self, _: &str) -> Result<AudioClip> {
        unreachable!("the probe streams")
    }
    async fn stream(
        &self,
        text: &str,
        out: tokio::sync::mpsc::UnboundedSender<AudioClip>,
    ) -> Result<()> {
        assert!(!text.is_empty() && text.len() < 80, "{text}");
        tokio::time::sleep(self.first).await;
        for _ in 0..3 {
            let _ = out.send(AudioClip {
                samples: vec![1; 2400],
                sample_rate: 24_000,
            });
            tokio::time::sleep(ms(20)).await;
        }
        Ok(())
    }
    async fn warm(&self) -> Result<()> {
        self.warmed.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.connect).await;
        Ok(())
    }
}

#[tokio::test]
async fn the_voice_probe_times_the_connection_apart_from_first_audio() {
    let v = Voice {
        connect: ms(120),
        first: ms(200),
        warmed: AtomicUsize::new(0),
    };
    let p = probe::voice(&v).await;
    assert_eq!(p.name, "voice");
    assert_eq!(v.warmed.load(Ordering::SeqCst), 1);
    let connect = p.part("connect").unwrap();
    let first = p.part("first audio").unwrap();
    let total = p.part("total").unwrap();
    assert!(connect >= ms(120) && connect < ms(200), "{p:?}");
    assert!(
        first >= ms(200) && first < ms(260),
        "first audio after the connect: {p:?}"
    );
    assert!(total >= ms(240), "{p:?}");
}

#[tokio::test]
async fn the_screenshot_probe_warms_up_then_takes_a_few() {
    let desktop = MockDesktop::default();
    let p = probe::screenshot(&desktop).await;
    assert_eq!(p.name, "screenshot");
    let shots = desktop
        .calls()
        .iter()
        .filter(|c| matches!(c, DesktopCall::Screenshot))
        .count();
    assert_eq!(shots, SHOTS);
    assert!(p.part("warm up").is_some() && p.part("median").is_some());
    assert!(p.part("worst").unwrap() >= p.part("median").unwrap());
}

#[test]
fn a_probe_prints_its_parts_in_whole_milliseconds() {
    let p = Probe {
        name: "model".into(),
        result: Ok(vec![
            ("first token", Duration::from_micros(900_400)),
            ("total", ms(1200)),
        ]),
    };
    assert_eq!(p.line(), "model: first token 900 ms, total 1200 ms");
    let failed = Probe {
        name: "voice".into(),
        result: Err("voice connection closed".into()),
    };
    assert_eq!(failed.line(), "voice: failed (voice connection closed)");
}

#[tokio::test]
async fn run_goes_through_every_probe_and_survives_failures() {
    let mut broken = Slow::new(0);
    broken.fails = true;
    let kit = Kit {
        stt: vec![
            ("openai", Box::new(Slow::new(10)) as Box<dyn SpeechToText>),
            ("whisper", Box::new(broken)),
        ],
        whisper: Some(Box::new(Slow::new(10))),
        model: Some(Arc::new(MockModel::new(["OK"])) as Arc<dyn ChatModel>),
        voice: Some(Box::new(Voice {
            connect: ms(5),
            first: ms(5),
            warmed: AtomicUsize::new(0),
        })),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
    };
    let probes = probe::run(kit).await;
    let names: Vec<&str> = probes.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "whisper",
            "stt openai",
            "stt whisper",
            "model",
            "voice",
            "screenshot"
        ]
    );
    assert!(probes[2].result.is_err());
    assert!(probes[0].result.is_ok() && probes[5].result.is_ok());
}

/// Notes the order its engines ran in.
struct Noted(&'static str, Arc<Mutex<Vec<&'static str>>>);

#[async_trait]
impl SpeechToText for Noted {
    async fn transcribe(&self, _: &AudioClip) -> Result<String> {
        self.1.lock().unwrap().push(self.0);
        Ok("okay".into())
    }
}

#[tokio::test]
async fn whispers_cold_run_is_the_first_whisper_run() {
    // Otherwise the `stt whisper` probe loads the model file first and `cold`
    // measures a warm run (on a hard disk the real load takes seconds).
    let order = Arc::new(Mutex::new(Vec::new()));
    let kit = Kit {
        stt: vec![(
            "whisper",
            Box::new(Noted("stt", order.clone())) as Box<dyn SpeechToText>,
        )],
        whisper: Some(Box::new(Noted("cold or warm", order.clone()))),
        model: None,
        voice: None,
        desktop: None,
    };
    probe::run(kit).await;
    assert_eq!(
        *order.lock().unwrap(),
        ["cold or warm", "cold or warm", "stt"]
    );
}

#[tokio::test]
async fn run_skips_what_the_kit_has_not() {
    let kit = Kit {
        stt: Vec::new(),
        whisper: None,
        model: None,
        voice: None,
        desktop: None,
    };
    assert!(probe::run(kit).await.is_empty());
}

/// An OpenAI key only (made up, never used here: nothing is run).
struct OpenAiKey;

impl Secrets for OpenAiKey {
    fn get(&self, provider: ProviderKind) -> Option<String> {
        (provider == ProviderKind::OpenAi).then(|| "sk-test-not-real".into())
    }
}

#[test]
fn the_kit_follows_the_config() {
    let local = probe::kit(&Config::default(), &cc_assistant::NoSecrets, None, None);
    let labels: Vec<&str> = local.stt.iter().map(|(l, _)| *l).collect();
    assert_eq!(labels, ["whisper"]);
    assert!(local.whisper.is_some() && local.voice.is_some());
    assert!(local.model.is_none() && local.desktop.is_none());

    let mut cfg = Config::default();
    cfg.voice.stt = SttEngine::OpenAi;
    let model = Arc::new(MockModel::new(["OK"])) as Arc<dyn ChatModel>;
    let cloud = probe::kit(&cfg, &OpenAiKey, Some(model), None);
    let labels: Vec<&str> = cloud.stt.iter().map(|(l, _)| *l).collect();
    assert_eq!(labels, ["openai", "whisper"]);
    assert!(cloud.model.is_some());
}
