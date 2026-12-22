//! After the wake word (`Voice::wake_command`): the pill shows Listening at
//! once, and a doubtful detection's local double check runs while his words
//! queue: nothing is recorded, transcribed (sent) or played until it accepts,
//! and a rejection is silent and leaves the queue to the detector. A check
//! that fails or takes longer than `WAKE_CHECK_TIMEOUT` lets the command
//! through, as before. Connections are warmed meanwhile (nothing of what he
//! says is sent). The check's transcript (often overheard speech) and a
//! follow-up's words never reach the log at INFO. Stamps of a command that
//! starts no foreground turn never reach a later one. No device is opened:
//! the microphone is a channel and there is no speaker.

use super::*;
use crate::testlog::Capture;
use crate::{UiEvent, VoiceState};
use async_trait::async_trait;
use cc_core::config::{Config, VoiceMode};
use cc_core::session::{Agent, AutoConfirm, ToolBox};
use cc_core::testing::MockModel;
use cc_core::traits::{SpeechToText, TextToSpeech};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// The command's speech to text: always the same words; counts its calls.
struct Says {
    words: &'static str,
    calls: AtomicUsize,
}

fn says(words: &'static str) -> Says {
    Says {
        words,
        calls: AtomicUsize::new(0),
    }
}

#[async_trait]
impl SpeechToText for Says {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.words.to_string())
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
    /// The command's speech to text (every engine of the chain).
    ears: Arc<Says>,
    tts: Arc<Warmed>,
    warmed: Arc<AtomicUsize>,
    sounds: Arc<crate::voice::RecordingSounds>,
    submitted: Arc<Mutex<Vec<String>>>,
    /// Whether the coordinator's interceptor handles each request (no turn).
    intercept: Arc<AtomicBool>,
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
    let ears = Arc::new(says("Juniper, open my email"));
    {
        let me = Arc::get_mut(&mut voice).unwrap();
        me.verifier = Some(check.clone() as Arc<dyn SpeechToText>);
        me.stt = ears.clone() as Arc<dyn SpeechToText>;
        me.tts = tts.clone() as Arc<dyn TextToSpeech>;
    }
    let sounds = Arc::new(crate::voice::RecordingSounds::default());
    voice.set_sounds(sounds.clone());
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
    let intercept = Arc::new(AtomicBool::new(false));
    let handles = intercept.clone();
    coordinator.set_interceptor(Arc::new(move |request: &str| {
        seen.lock().unwrap().push(request.to_string());
        handles.load(Ordering::SeqCst)
    }));
    Rig {
        voice,
        ui,
        check,
        ears,
        tts,
        warmed,
        sounds,
        submitted,
        intercept,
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

/// Run `wake_command` in the background (a score of 0.5 is doubtful:
/// checked); whether a command was submitted.
fn wake(r: &Rig, score: f32) -> tokio::task::JoinHandle<bool> {
    let (voice, coordinator) = (r.voice.clone(), r.coordinator.clone());
    tokio::spawn(async move {
        let mut rx = speech();
        let woke = voice
            .wake_command(&mut rx, Vec::new(), heard(), "juniper", score, &coordinator)
            .await;
        woke == Woke::Command { submitted: true }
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

#[tokio::test(start_paused = true)]
async fn a_check_that_never_ends_is_given_up_on_in_time() {
    let r = rig(None, 0);
    let started = tokio::time::Instant::now();
    assert!(wake(&r, 0.5).await.unwrap(), "fails open");
    let took = started.elapsed();
    assert!(took >= WAKE_CHECK_TIMEOUT, "{took:?}");
    assert!(
        took < WAKE_CHECK_TIMEOUT + Duration::from_millis(1500),
        "{took:?}"
    );
    assert!(WAKE_CHECK_TIMEOUT <= Duration::from_secs(8));
    assert_eq!(*r.submitted.lock().unwrap(), ["open my email"]);
}

#[tokio::test(start_paused = true)]
async fn a_slow_check_on_an_old_pc_still_rejects_a_look_alike() {
    // Whisper on the detection clip takes 3 s on an older dual-core PC: its
    // verdict is waited for, not thrown away, so the filter stays on.
    let r = rig(Some(Ok("paper towels")), 3000);
    assert!(!wake(&r, 0.5).await.unwrap());
    assert!(r.submitted.lock().unwrap().is_empty(), "nothing submitted");
}

#[tokio::test(flavor = "current_thread")]
async fn nothing_of_a_rejected_detection_is_transcribed_played_or_taken() {
    // The check takes longer than he talks: still nothing goes to speech to
    // text (often the cloud), no tock plays, and every queued sample is left
    // for the wake word detector.
    let r = rig(Some(Ok("paper towels")), 300);
    let mut rx = speech();
    let woke = r
        .voice
        .wake_command(&mut rx, Vec::new(), heard(), "juniper", 0.5, &r.coordinator)
        .await;
    assert_eq!(woke, Woke::LookAlike);
    assert_eq!(r.ears.calls.load(Ordering::SeqCst), 0, "transcribed");
    assert!(r.sounds.tones().is_empty(), "{:?}", r.sounds.tones());
    let mut left = 0;
    while rx.try_recv().is_ok() {
        left += 1;
    }
    assert_eq!(left, 200, "the queued audio was taken");
}

#[tokio::test]
async fn an_accepted_doubtful_detection_takes_what_queued_during_the_check() {
    let r = rig(Some(Ok("Juniper")), 300);
    assert!(wake(&r, 0.5).await.unwrap());
    assert_eq!(*r.submitted.lock().unwrap(), ["open my email"]);
    assert_eq!(r.ears.calls.load(Ordering::SeqCst), 1);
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
    let woke = r
        .voice
        .wake_command(&mut rx, Vec::new(), heard(), "juniper", 0.5, &r.coordinator)
        .await;
    assert_eq!(woke, Woke::LookAlike);
    logs.assert_never("Bartholomew");
    logs.assert_never("towels");
}

#[tokio::test(flavor = "current_thread")]
async fn a_follow_up_not_for_me_is_not_logged() {
    let logs = Capture::start();
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(says("tell Bartholomew the pills are in"));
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
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(says("and the one after that"));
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

/// The turn clock's record of the next foreground turn after `r`'s command.
fn next_turn(r: &Rig) -> cc_core::timing::TurnTiming {
    let clock = r.voice.clock().clone();
    clock.started(Instant::now());
    clock.finished(Instant::now()).unwrap()
}

#[tokio::test]
async fn a_background_request_leaves_no_stamps_for_a_later_turn() {
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt =
        Arc::new(says("Juniper, in the background, check my email"));
    assert!(wake(&r, 0.95).await.unwrap(), "submitted");
    // A typed request later is not timed from his speech.
    let t = next_turn(&r);
    assert_eq!(
        (t.stt, t.queued, t.speech_end_to_first_audio),
        (None, None, None)
    );
}

#[tokio::test]
async fn a_request_the_interceptor_handles_leaves_no_stamps() {
    let r = rig(Some(Ok("Juniper")), 0);
    r.intercept.store(true, Ordering::SeqCst);
    assert!(wake(&r, 0.95).await.unwrap(), "submitted");
    let t = next_turn(&r);
    assert_eq!((t.stt, t.queued), (None, None), "{t:?}");
}

#[tokio::test]
async fn a_foreground_request_keeps_its_stamps() {
    let r = rig(Some(Ok("Juniper")), 0);
    assert!(wake(&r, 0.95).await.unwrap());
    assert!(next_turn(&r).stt.is_some());
}

#[path = "own_tests.rs"]
mod own_tests;

#[path = "hold_tests.rs"]
mod hold_tests;
