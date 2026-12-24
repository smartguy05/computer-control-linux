//! Carrying on after a cut-off, through the voice (`carry.rs`): a command
//! that started a foreground turn opens the window (with `voice.carry_on_ms`),
//! speech in it replaces the turn with the joined words, the turn acting or
//! answering closes it (the new words are then a steering note), noise does
//! nothing, and his words never reach the log at INFO. No device: the
//! microphone is a channel and there is no speaker.

use super::super::listen::Heard;
use super::*;
use crate::testlog::Capture;
use cc_core::config::{Config, VoiceMode};
use cc_core::session::{Agent, AutoConfirm, ToolBox};
use cc_core::testing::MockModel;
use cc_core::traits::{AudioClip, SpeechToText};
use cc_core::{Action, ActionKind, StepPlan};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The rest of what he said: always the same words.
struct Says(&'static str);

#[async_trait::async_trait]
impl SpeechToText for Says {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        Ok(self.0.to_string())
    }
}

struct Rig {
    voice: Arc<Voice>,
    coordinator: Arc<Coordinator>,
    events: tokio::sync::mpsc::UnboundedReceiver<AgentEvent>,
    /// What went through the interceptor (every routed request).
    routed: Arc<Mutex<Vec<String>>>,
}

/// Hands-free with `carry_on_ms`; every turn answers after 800 ms, so the
/// first is still running when he goes on.
fn rig(carry_on_ms: u32, rest: &'static str) -> Rig {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.wake = true;
    cfg.voice.output_device = "no such speaker (test)".into();
    cfg.voice.carry_on_ms = carry_on_ms;
    let mut voice = Voice::new(
        &cfg,
        async_channel::unbounded().0,
        Arc::new(crate::NoSecrets),
    );
    Arc::get_mut(&mut voice).unwrap().stt = Arc::new(Says(rest));
    let (tx, events) = tokio::sync::mpsc::unbounded_channel();
    let factory: cc_core::workers::AgentFactory = Arc::new(|| Agent {
        model: Arc::new(
            MockModel::new([r#"{"action":"done","message":"done"}"#])
                .delayed(Duration::from_millis(800)),
        ),
        desktop: None,
        tools: ToolBox::new(Vec::new()),
        confirmer: Arc::new(AutoConfirm),
        settings: Default::default(),
        history: Default::default(),
        context: None,
        privacy: None,
    });
    let coordinator = Arc::new(Coordinator::new(factory, tx));
    let routed = Arc::new(Mutex::new(Vec::new()));
    let seen = routed.clone();
    coordinator.set_interceptor(Arc::new(move |r: &str| {
        seen.lock().unwrap().push(r.to_string());
        false
    }));
    Rig {
        voice,
        coordinator,
        events,
        routed,
    }
}

/// A second of speech then quiet, already queued; the microphone stays open.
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
    std::mem::forget(tx);
    rx
}

/// He said `words`; they were sent and their turn started.
async fn sent(r: &mut Rig, words: &str) {
    assert!(
        r.voice
            .take_command(Heard::Text(words.into()), &r.coordinator)
            .await
    );
    started(r).await;
}

/// The prompt of the next turn that starts (5 s at most).
async fn started(r: &mut Rig) -> String {
    loop {
        let e = tokio::time::timeout(Duration::from_secs(5), r.events.recv())
            .await
            .expect("a turn starts")
            .expect("channel open");
        if let AgentEvent::Started { worker: 0, prompt } = e {
            return prompt;
        }
    }
}

/// The prompts of the turns that start within `within`.
async fn more_started(r: &mut Rig, within: Duration) -> Vec<String> {
    let mut prompts = Vec::new();
    let deadline = tokio::time::Instant::now() + within;
    while let Ok(Some(e)) = tokio::time::timeout_at(deadline, r.events.recv()).await {
        if let AgentEvent::Started { worker: 0, prompt } = e {
            prompts.push(prompt);
        }
    }
    prompts
}

fn planned_click() -> AgentEvent {
    AgentEvent::Planned {
        worker: 0,
        action: Action {
            action: ActionKind::Click,
            ..Action::done("")
        },
        at: None,
        plan: StepPlan::Runs,
    }
}

#[tokio::test]
async fn going_on_soon_after_a_command_sends_the_joined_words_in_its_place() {
    let mut r = rig(5000, "from Bob");
    sent(&mut r, "open my email").await;
    assert!(r.voice.carry_on_open());
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    assert_eq!(
        more_started(&mut r, Duration::from_millis(1500)).await,
        ["open my email from Bob"],
        "a new turn with the joined words"
    );
    // Not routed again: never a steering note, never a second interception.
    assert_eq!(*r.routed.lock().unwrap(), ["open my email"]);
    assert_eq!(
        r.voice.last_exchange.lock().unwrap().0,
        "open my email from Bob"
    );
    assert!(r.voice.carry_on_open(), "he may pause again");
}

#[tokio::test]
async fn after_the_turn_acted_the_new_words_are_a_steering_note() {
    let mut r = rig(5000, "from Bob");
    sent(&mut r, "open my email").await;
    r.voice.on_turn_event(&planned_click());
    assert!(!r.voice.carry_on_open());
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    // The usual mid-task path: the running turn takes it as a note (one it
    // did not get to read is its next request), never routed again.
    assert_eq!(*r.routed.lock().unwrap(), ["open my email"]);
    assert_eq!(
        more_started(&mut r, Duration::from_millis(1500)).await,
        ["from Bob"]
    );
}

#[tokio::test]
async fn after_the_turn_answered_the_new_words_are_dropped() {
    // Without the wake word they are never a new command once it answered.
    let mut r = rig(5000, "from Bob");
    sent(&mut r, "open my email").await;
    r.voice.on_turn_event(&planned_click());
    r.voice.on_turn_event(&AgentEvent::Reply {
        worker: 0,
        text: "Done.".into(),
    });
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    assert_eq!(*r.routed.lock().unwrap(), ["open my email"]);
    assert!(
        more_started(&mut r, Duration::from_millis(1500))
            .await
            .is_empty()
    );
}

/// Speech that arrives as he says it (20 ms a chunk): a second of it, then
/// quiet; the microphone stays open.
fn live_speech() -> tokio::sync::mpsc::UnboundedReceiver<Vec<i16>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        let loud: Vec<i16> = (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect();
        for i in 0..250 {
            let chunk = if i < 50 { loud.clone() } else { vec![0; 320] };
            if tx.send(chunk).is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
    });
    rx
}

#[tokio::test]
async fn our_own_voice_beginning_as_he_goes_on_drops_the_recording() {
    // On speakers the clip would hold the reply too ("…tomorrow it's sunny"):
    // nothing of it is joined, noted or sent.
    let mut r = rig(5000, "in Boston tomorrow it's sunny");
    sent(&mut r, "what's the weather").await;
    let voice = r.voice.clone();
    let speaking = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        voice
            .talking
            .store(true, std::sync::atomic::Ordering::SeqCst);
    };
    let mut mic = live_speech();
    tokio::join!(
        r.voice.carry_on(&mut mic, Vec::new(), &r.coordinator),
        speaking
    );
    r.voice
        .talking
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(
        more_started(&mut r, Duration::from_millis(1500))
            .await
            .is_empty()
    );
    assert_eq!(*r.routed.lock().unwrap(), ["what's the weather"]);
    assert!(!r.voice.carry_on_open());
}

#[tokio::test]
async fn a_spoken_stop_as_he_goes_on_stops_the_turn() {
    let mut r = rig(5000, "no wait, stop");
    sent(&mut r, "delete the file on my desktop").await;
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    let mut stopped = false;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(1500);
    while let Ok(Some(e)) = tokio::time::timeout_at(deadline, r.events.recv()).await {
        match e {
            AgentEvent::Started { prompt, .. } => panic!("a new turn: {prompt}"),
            AgentEvent::Error { worker: 0, .. } => stopped = true,
            AgentEvent::Reply { worker: 0, .. } => panic!("the turn went on"),
            _ => {}
        }
    }
    assert!(stopped, "the turn was stopped");
    assert!(!r.voice.carry_on_open());
}

/// Hears `parts` in turn, one per recording.
struct Parts(Mutex<Vec<&'static str>>);

#[async_trait::async_trait]
impl SpeechToText for Parts {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        Ok(self.0.lock().unwrap().remove(0).to_string())
    }
}

#[tokio::test]
async fn a_second_pause_is_carried_on_too() {
    let mut r = rig(5000, "");
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(Parts(Mutex::new(vec![
        "about Christmas dinner",
        "and tell him to bring the pie",
    ])));
    sent(&mut r, "send an email to my son").await;
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    assert_eq!(
        started(&mut r).await,
        "send an email to my son about Christmas dinner"
    );
    assert!(r.voice.carry_on_open());
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    assert_eq!(
        more_started(&mut r, Duration::from_millis(1500)).await,
        ["send an email to my son about Christmas dinner and tell him to bring the pie"]
    );
}

#[tokio::test]
async fn a_reply_beginning_closes_the_window() {
    let mut r = rig(5000, "from Bob");
    sent(&mut r, "open my email").await;
    r.voice.on_turn_event(&AgentEvent::ReplyDelta {
        worker: 0,
        text: "Your".into(),
    });
    assert!(!r.voice.carry_on_open());
}

#[tokio::test]
async fn a_background_assistants_steps_leave_it_open() {
    let mut r = rig(5000, "from Bob");
    sent(&mut r, "open my email").await;
    r.voice.on_turn_event(&AgentEvent::Finished {
        worker: cc_core::workers::BACKGROUND_BASE,
    });
    assert!(r.voice.carry_on_open());
}

#[tokio::test]
async fn noise_leaves_the_turn_alone() {
    let mut r = rig(5000, "[BLANK_AUDIO]");
    sent(&mut r, "open my email").await;
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    assert!(
        more_started(&mut r, Duration::from_millis(1200))
            .await
            .is_empty()
    );
    assert_eq!(*r.routed.lock().unwrap(), ["open my email"]);
    assert!(r.voice.carry_on_open(), "he may still go on");
}

#[tokio::test]
async fn off_by_default() {
    let mut r = rig(0, "from Bob");
    sent(&mut r, "open my email").await;
    assert!(!r.voice.carry_on_open());
}

#[tokio::test]
async fn a_request_that_starts_no_foreground_turn_opens_nothing() {
    let r = rig(5000, "from Bob");
    assert!(
        r.voice
            .take_command(
                Heard::Text("in the background, check my email".into()),
                &r.coordinator
            )
            .await
    );
    assert!(!r.voice.carry_on_open());
}

#[tokio::test]
async fn a_carried_on_turn_is_timed_as_one() {
    let mut r = rig(5000, "from Bob");
    sent(&mut r, "open my email").await;
    let clock = r.voice.clock().clone();
    // The first turn started (the session stamps it from its events).
    clock.started(Instant::now());
    tokio::time::sleep(Duration::from_millis(200)).await;
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    clock.ended(Instant::now());
    clock.started(Instant::now());
    let t = clock.finished(Instant::now()).unwrap();
    let ran = t.carried_on.expect("a carried-on turn");
    assert!(ran >= Duration::from_millis(200), "{t:?}");
    assert_eq!(t.follow_up_check, None, "no 'was that for me?' check");
    assert!(t.stt.is_some(), "the rest was transcribed: {t:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn his_words_never_reach_the_log_at_info() {
    let logs = Capture::start();
    let mut r = rig(5000, "about Bartholomew's pills");
    sent(&mut r, "call the pharmacy").await;
    r.voice
        .carry_on(&mut speech(), Vec::new(), &r.coordinator)
        .await;
    logs.assert_never("Bartholomew");
    logs.assert_never("pills");
    logs.assert_never("pharmacy");
}

/// "Do that here" begun in the window and ended after the turn had handed the
/// task to the background: acted on, never dropped, joined or a stop.
#[tokio::test]
async fn a_control_phrase_as_he_goes_on_is_taken() {
    for said in [
        "Actually do that here instead of the background.",
        "Stop that download.",
    ] {
        for over in [true, false] {
            let mut r = rig(5000, said);
            r.voice.recognise_controls(Arc::new(move |t| t == said));
            sent(&mut r, "download the free BSD ISO").await;
            if over {
                r.voice.on_turn_event(&planned_click());
                r.voice.on_turn_event(&AgentEvent::Reply {
                    worker: 0,
                    text: "I'll download it.".into(),
                });
            }
            r.voice
                .carry_on(&mut speech(), Vec::new(), &r.coordinator)
                .await;
            let routed = r.routed.lock().unwrap().clone();
            assert_eq!(routed, ["download the free BSD ISO", said], "{over}");
        }
    }
}

/// He began to speak before our question was asked: that yes is no answer.
#[tokio::test]
async fn a_yes_as_he_goes_on_answers_nothing() {
    for said in ["Yes.", "Yes, click it.", "No."] {
        let mut r = rig(5000, said);
        r.voice.recognise_controls(Arc::new(|_| true));
        sent(&mut r, "open my email").await;
        r.voice.on_turn_event(&planned_click());
        r.voice.on_turn_event(&AgentEvent::Reply {
            worker: 0,
            text: "Shall I open it?".into(),
        });
        r.voice
            .carry_on(&mut speech(), Vec::new(), &r.coordinator)
            .await;
        assert_eq!(*r.routed.lock().unwrap(), ["open my email"], "{said}");
    }
}
