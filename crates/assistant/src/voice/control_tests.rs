//! A recognised control phrase is taken at once: no turn check, no thinking
//! pause, no follow-up check. The scores are those of his log (2026-12-24).
//! No device: the microphone is a channel.

use super::*;
use async_trait::async_trait;
use cc_core::session::{Agent, AutoConfirm, ToolBox};
use cc_core::testing::MockModel;
use cc_core::traits::AudioClip;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

const HERE: &str = "Actually do that here instead of the background.";

struct Says(&'static str);

#[async_trait]
impl SpeechToText for Says {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        Ok(self.0.to_string())
    }
}

struct Check {
    p: f32,
    asked: AtomicUsize,
}

#[async_trait]
impl Judge for Check {
    async fn probability(&self, _: &str, _: &str) -> cc_core::Result<f32> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(self.p)
    }
}

/// A voice that hears `said`, which the turn check scores `p`, and knows
/// `HERE` and "stop that download" for control phrases.
fn voice(said: &'static str, p: f32) -> (Arc<Voice>, Arc<Check>, async_channel::Receiver<UiEvent>) {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.wake = true;
    cfg.voice.thinking_pause_ms = 1500;
    cfg.voice.output_device = "no such speaker (test)".into();
    let (tx, ui) = async_channel::unbounded();
    let mut voice = Voice::new(&cfg, tx, Arc::new(crate::NoSecrets));
    let check = Arc::new(Check {
        p,
        asked: AtomicUsize::new(0),
    });
    let me = Arc::get_mut(&mut voice).unwrap();
    me.stt = Arc::new(Says(said));
    me.verifier = None;
    me.judge = Some(check.clone());
    me.wake_phrase = Some("Juniper".into());
    voice.recognise_controls(Arc::new(|t: &str| {
        let words = |t: &str| {
            let t = t.to_lowercase().replace([',', '.'], " ");
            t.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        [words(HERE), words("Stop that download.")].contains(&words(t))
    }));
    (voice, check, ui)
}

/// A second of speech and quiet; the microphone stays open.
fn mic(speech: bool) -> UnboundedReceiver<Vec<i16>> {
    let (tx, rx) = unbounded_channel();
    if speech {
        let loud: Vec<i16> = (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect();
        for _ in 0..50 {
            tx.send(loud.clone()).unwrap();
        }
        for _ in 0..150 {
            tx.send(vec![0; 320]).unwrap();
        }
    }
    std::mem::forget(tx);
    rx
}

async fn hear(voice: &Voice) -> (String, Duration) {
    let clip = AudioClip {
        samples: vec![9000; 16_000],
        sample_rate: 16_000,
    };
    let began = Instant::now();
    let text = voice.hear(&mut mic(false), clip).await.unwrap();
    (text, began.elapsed())
}

#[tokio::test]
async fn a_control_phrase_waits_for_no_turn_check() {
    for said in [
        HERE,
        "Stop that download.",
        // Said with the name, which is taken off later.
        "Juniper, stop that download.",
    ] {
        let (v, check, _ui) = voice(said, 0.40);
        let (text, took) = hear(&v).await;
        assert_eq!(text, said);
        assert_eq!(check.asked.load(Ordering::SeqCst), 0, "{said}");
        assert!(took < Duration::from_millis(500), "{said}: {took:?}");
    }
}

#[tokio::test]
async fn other_words_are_checked_as_before() {
    let (v, check, _ui) = voice("stop that download when it is done", 0.40);
    let (_, took) = hear(&v).await;
    assert_eq!(check.asked.load(Ordering::SeqCst), 1);
    assert!(took >= Duration::from_millis(1400), "{took:?}");
}

/// What `said` in the follow-up window sends, with a model that would say it
/// was not for the assistant, and how often that model was asked.
async fn follow_up(said: &'static str) -> (Option<String>, usize) {
    let (v, _, ui) = voice(said, 0.95);
    let factory: cc_core::workers::AgentFactory = Arc::new(|| Agent {
        model: Arc::new(MockModel::new(["{}"]).delayed(Duration::from_secs(600))),
        desktop: None,
        tools: ToolBox::new(Vec::new()),
        confirmer: Arc::new(AutoConfirm),
        settings: Default::default(),
        history: Default::default(),
        context: None,
        privacy: None,
    });
    let coordinator = Coordinator::new(factory, unbounded_channel().0);
    let model = MockModel::new([r#"{"to_assistant": false}"#]);
    v.follow_up(&mut mic(true), Vec::new(), &coordinator, &model)
        .await;
    let mut sent = None;
    while let Ok(e) = ui.try_recv() {
        if let UiEvent::UserSaid(text) = e {
            sent = Some(text);
        }
    }
    (sent, model.calls())
}

#[tokio::test]
async fn a_control_phrase_waits_for_no_follow_up_check() {
    assert_eq!(follow_up(HERE).await, (Some(HERE.into()), 0));
    let thinking = follow_up("hmm, I will have to think about that").await;
    assert_eq!(thinking, (None, 1), "anything else is still checked");
}

/// His name at the end or in the middle is no part of the phrase.
#[tokio::test]
async fn the_name_may_stand_anywhere() {
    for said in [
        "Stop that download, Juniper.",
        "Juniper, stop that download.",
        "Stop, Juniper, that download.",
    ] {
        let (v, _, _ui) = voice("", 0.40);
        assert!(v.is_control(said), "{said}");
        assert!(v.is_order(said), "{said}");
    }
    let (v, _, _ui) = voice("", 0.40);
    assert!(!v.is_control("Stop that download, Jupiter."));
}
