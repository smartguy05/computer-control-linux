//! After the wake word (`Voice::wake_command`): listening starts at once and the
//! local double check runs beside it, so it never delays the listening cue. A
//! command is dropped silently only when the check rejects it before it is
//! submitted; a check that fails or takes longer than `WAKE_CHECK_TIMEOUT`
//! lets it through, as before. Connections are warmed meanwhile (nothing of
//! what he says is sent). The check's transcript (often overheard speech) and
//! a follow-up's words never reach the log at INFO. No device is opened: the
//! microphone is a channel and there is no speaker.

use super::*;
use crate::testlog::Capture;
use crate::{UiEvent, VoiceState};
use async_trait::async_trait;
use cc_core::config::{Config, VoiceMode};
use cc_core::session::{Agent, AutoConfirm, ToolBox};
use cc_core::testing::MockModel;
use cc_core::traits::{SpeechToText, TextToSpeech};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The wake word's double check: answers `answer` after `delay`, or never.
struct Check {
    answer: Option<Result<&'static str, &'static str>>,
    delay: Duration,
    calls: AtomicUsize,
}

#[async_trait]
impl SpeechToText for Check {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.delay).await;
        match self.answer {
            Some(Ok(text)) => Ok(text.to_string()),
            Some(Err(e)) => Err(cc_core::CoreError::Audio(e.into())),
            None => std::future::pending().await,
        }
    }
}

/// The command's speech to text: always the same words.
struct Says(&'static str);

#[async_trait]
impl SpeechToText for Says {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        Ok(self.0.to_string())
    }
}

/// A reply voice that only counts how often it was warmed.
#[derive(Default)]
struct Warmed(AtomicUsize);

#[async_trait]
impl TextToSpeech for Warmed {
    async fn synthesize(&self, _: &str) -> cc_core::Result<AudioClip> {
        Ok(AudioClip::default())
    }
    async fn warm(&self) -> cc_core::Result<()> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

struct Rig {
    voice: Arc<Voice>,
    ui: async_channel::Receiver<UiEvent>,
    check: Arc<Check>,
    tts: Arc<Warmed>,
    warmed: Arc<AtomicUsize>,
    submitted: Arc<Mutex<Vec<String>>>,
    coordinator: Arc<Coordinator>,
}

fn rig(answer: Option<Result<&'static str, &'static str>>, delay_ms: u64) -> Rig {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.wake = true;
    cfg.voice.output_device = "no such speaker (test)".into();
    let (ui_tx, ui) = async_channel::unbounded();
    let mut voice = Voice::new(&cfg, ui_tx, Arc::new(crate::NoSecrets));
    let check = Arc::new(Check {
        answer,
        delay: Duration::from_millis(delay_ms),
        calls: AtomicUsize::new(0),
    });
    let tts = Arc::new(Warmed::default());
    {
        let me = Arc::get_mut(&mut voice).unwrap();
        me.verifier = Some(check.clone() as Arc<dyn SpeechToText>);
        me.stt = Arc::new(Says("Juniper, open my email"));
        me.tts = tts.clone() as Arc<dyn TextToSpeech>;
    }
    let warmed = Arc::new(AtomicUsize::new(0));
    let counter = warmed.clone();
    voice.on_warm(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    let (events, _) = tokio::sync::mpsc::unbounded_channel();
    let factory: cc_core::workers::AgentFactory = Arc::new(|| Agent {
        model: Arc::new(MockModel::new(Vec::<String>::new())),
        desktop: None,
        tools: ToolBox::new(Vec::new()),
        confirmer: Arc::new(AutoConfirm),
        settings: Default::default(),
        history: Default::default(),
        context: None,
        privacy: None,
    });
    let coordinator = Arc::new(Coordinator::new(factory, events));
    let submitted = Arc::new(Mutex::new(Vec::new()));
    let seen = submitted.clone();
    coordinator.set_interceptor(Arc::new(move |request: &str| {
        seen.lock().unwrap().push(request.to_string());
        true
    }));
    Rig {
        voice,
        ui,
        check,
        tts,
        warmed,
        submitted,
        coordinator,
    }
}

/// A second of speech then a pause, already queued (said in one breath).
fn speech() -> tokio::sync::mpsc::UnboundedReceiver<Vec<i16>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let loud: Vec<i16> = (0..320)
        .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
        .collect();
    for _ in 0..50 {
        tx.send(loud.clone()).unwrap();
    }
    for _ in 0..150 {
        tx.send(vec![0; 320]).unwrap();
    }
    // Keep the microphone open past the test.
    std::mem::forget(tx);
    rx
}

fn heard() -> AudioClip {
    AudioClip {
        samples: vec![500; 16_000],
        sample_rate: 16_000,
    }
}

/// Run `wake_command` in the background with a doubtful score (0.5: checked).
fn wake(r: &Rig, score: f32) -> tokio::task::JoinHandle<bool> {
    let (voice, coordinator) = (r.voice.clone(), r.coordinator.clone());
    tokio::spawn(async move {
        let mut rx = speech();
        voice
            .wake_command(&mut rx, Vec::new(), heard(), "juniper", score, &coordinator)
            .await
    })
}

/// When Listening was first shown, from now (waits up to `within`).
async fn listening_after(r: &Rig, within: Duration) -> Option<Duration> {
    let started = Instant::now();
    let wait = async {
        while let Ok(e) = r.ui.recv().await {
            if matches!(e, UiEvent::Voice(VoiceState::Listening)) {
                return started.elapsed();
            }
        }
        Duration::MAX
    };
    tokio::time::timeout(within, wait).await.ok()
}

#[tokio::test]
async fn listening_starts_before_a_slow_check_ends() {
    let r = rig(Some(Ok("Juniper")), 800);
    let task = wake(&r, 0.5);
    let shown = listening_after(&r, Duration::from_millis(300)).await;
    assert!(shown.is_some(), "Listening waited for the check");
    assert!(
        task.await.unwrap(),
        "an accepted wake word's command is submitted"
    );
    assert_eq!(*r.submitted.lock().unwrap(), ["open my email"]);
    assert_eq!(r.check.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_rejected_check_drops_the_command_silently() {
    let r = rig(Some(Ok("paper towels")), 300);
    let task = wake(&r, 0.5);
    assert!(!task.await.unwrap());
    assert!(r.submitted.lock().unwrap().is_empty(), "nothing submitted");
    // Silently: no "I didn't catch that", no transcript shown.
    while let Ok(e) = r.ui.try_recv() {
        assert!(
            !matches!(e, UiEvent::Notice(_) | UiEvent::UserSaid(_)),
            "{e:?}"
        );
    }
}

#[tokio::test]
async fn a_failing_check_lets_the_command_through() {
    let r = rig(Some(Err("whisper failed")), 50);
    assert!(wake(&r, 0.5).await.unwrap());
    assert_eq!(*r.submitted.lock().unwrap(), ["open my email"]);
}

#[tokio::test]
async fn a_check_that_never_ends_is_given_up_on_in_time() {
    let r = rig(None, 0);
    let started = Instant::now();
    assert!(wake(&r, 0.5).await.unwrap(), "fails open");
    let took = started.elapsed();
    assert!(
        took < WAKE_CHECK_TIMEOUT + Duration::from_millis(1500),
        "{took:?}"
    );
    assert!(WAKE_CHECK_TIMEOUT <= Duration::from_secs(3));
    assert_eq!(*r.submitted.lock().unwrap(), ["open my email"]);
}

#[tokio::test]
async fn a_confident_detection_is_not_checked() {
    let r = rig(Some(Ok("paper")), 0);
    assert!(wake(&r, 0.95).await.unwrap());
    assert_eq!(r.check.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn the_wake_word_warms_the_connections() {
    let r = rig(Some(Ok("Juniper")), 0);
    wake(&r, 0.5).await.unwrap();
    assert_eq!(r.tts.0.load(Ordering::SeqCst), 1, "the reply voice");
    assert_eq!(r.warmed.load(Ordering::SeqCst), 1, "the session's hook");
}

#[tokio::test]
async fn the_clock_sees_listening_before_the_check_ends() {
    let r = rig(Some(Ok("Juniper")), 600);
    wake(&r, 0.5).await.unwrap();
    let clock = r.voice.clock().clone();
    clock.started(Instant::now());
    let t = clock.finished(Instant::now()).expect("the command's turn");
    assert!(
        t.wake_to_listening.unwrap() < Duration::from_millis(300),
        "{t:?}"
    );
    assert!(t.wake_check.unwrap() >= Duration::from_millis(600), "{t:?}");
    assert!(
        t.stt.is_some() && t.speech_end_to_transcript.is_some(),
        "{t:?}"
    );
}

#[tokio::test]
async fn a_rejected_wake_word_leaves_no_stamps() {
    let r = rig(Some(Ok("paper")), 100);
    wake(&r, 0.5).await.unwrap();
    let clock = r.voice.clock().clone();
    clock.started(Instant::now());
    let t = clock.finished(Instant::now()).unwrap();
    assert_eq!(t.wake_to_listening, None, "{t:?}");
    assert_eq!(t.stt, None, "{t:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn an_overheard_look_alike_is_not_logged() {
    let logs = Capture::start();
    let r = rig(Some(Ok("paper towels for Bartholomew")), 0);
    let mut rx = speech();
    let submitted = r
        .voice
        .wake_command(&mut rx, Vec::new(), heard(), "juniper", 0.5, &r.coordinator)
        .await;
    assert!(!submitted);
    logs.assert_never("Bartholomew");
    logs.assert_never("towels");
}

#[tokio::test(flavor = "current_thread")]
async fn a_follow_up_not_for_me_is_not_logged() {
    let logs = Capture::start();
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(Says("tell Bartholomew the pills are in"));
    let model = MockModel::new([r#"{"to_assistant": false}"#]);
    let mut rx = speech();
    r.voice
        .follow_up(&mut rx, Vec::new(), &r.coordinator, &model)
        .await;
    assert!(r.submitted.lock().unwrap().is_empty());
    logs.assert_never("Bartholomew");
    logs.assert_never("pills");
}

#[tokio::test]
async fn a_follow_up_has_its_check_timed() {
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(Says("and the one after that"));
    let model = MockModel::new([r#"{"to_assistant": true}"#]);
    let mut rx = speech();
    r.voice
        .follow_up(&mut rx, Vec::new(), &r.coordinator, &model)
        .await;
    assert_eq!(*r.submitted.lock().unwrap(), ["and the one after that"]);
    let clock = r.voice.clock().clone();
    clock.started(Instant::now());
    let t = clock.finished(Instant::now()).unwrap();
    assert!(t.follow_up_check.is_some(), "{t:?}");
    assert!(t.stt.is_some(), "{t:?}");
}
