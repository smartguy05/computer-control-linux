//! One Stop ends any listening but the wake word's (`Voice::stop`): whatever is
//! being recorded, transcribed or checked in the hands-free loop then never
//! becomes a request, nothing more is shown but the resting state, and the loop
//! is free for the wake word at once. Reported 2026-12-23: a follow-up went on
//! recording for 14 s after Stop, and was transcribed. No device: the
//! microphone is a channel and there is no speaker.

use super::*;
use async_trait::async_trait;
use cc_core::session::{Agent, AutoConfirm, ToolBox};
use cc_core::testing::MockModel;
use cc_core::traits::AudioClip;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

type Mic = UnboundedReceiver<Vec<i16>>;

/// Speech to text that gives each clip the next words, once it is let.
struct Ears {
    words: Mutex<Vec<&'static str>>,
    calls: AtomicUsize,
    let_go: Semaphore,
}

#[async_trait]
impl SpeechToText for Ears {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.let_go.acquire().await.unwrap().forget();
        Ok(self.words.lock().unwrap().remove(0).to_string())
    }
}

/// A turn check that answers `0` (unfinished), or never.
struct Check {
    answers: bool,
    calls: AtomicUsize,
}

#[async_trait]
impl Judge for Check {
    async fn probability(&self, _: &str, _: &str) -> cc_core::Result<f32> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if !self.answers {
            std::future::pending::<()>().await;
        }
        Ok(0.0)
    }
}

struct Rig {
    voice: Arc<Voice>,
    ui: async_channel::Receiver<UiEvent>,
    ears: Arc<Ears>,
    check: Arc<Check>,
    sounds: Arc<RecordingSounds>,
    coordinator: Arc<Coordinator>,
    events: UnboundedReceiver<AgentEvent>,
    not_caught: Arc<AtomicUsize>,
}

/// `let_go`: how many clips are transcribed before the ears wait. Every turn
/// waits for its model for ever.
fn rig(words: &[&'static str], let_go: usize, check_answers: bool) -> Rig {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.wake = true;
    cfg.voice.state_cues = true;
    cfg.voice.output_device = "no such speaker (test)".into();
    let (ui_tx, ui) = async_channel::unbounded();
    let mut voice = Voice::new(&cfg, ui_tx, Arc::new(crate::NoSecrets));
    let ears = Arc::new(Ears {
        words: Mutex::new(words.to_vec()),
        calls: AtomicUsize::new(0),
        let_go: Semaphore::new(let_go),
    });
    let check = Arc::new(Check {
        answers: check_answers,
        calls: AtomicUsize::new(0),
    });
    let me = Arc::get_mut(&mut voice).unwrap();
    me.stt = ears.clone();
    me.verifier = None;
    me.judge = Some(check.clone());
    // The hands-free loop is on, so the voice rests waiting for the wake word.
    *me.hands_free.lock().unwrap() = Some(tokio::spawn(std::future::pending()));
    let sounds = Arc::new(RecordingSounds::default());
    voice.set_sounds(sounds.clone());
    let not_caught = Arc::new(AtomicUsize::new(0));
    let counter = not_caught.clone();
    voice.on_not_caught(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    let (tx, events) = unbounded_channel();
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
    Rig {
        voice,
        ui,
        ears,
        check,
        sounds,
        coordinator: Arc::new(Coordinator::new(factory, tx)),
        events,
        not_caught,
    }
}

/// A second of speech, then quiet when he `ended`; the microphone stays open.
fn speech(ended: bool) -> Mic {
    let (tx, rx) = unbounded_channel();
    let loud: Vec<i16> = (0..320)
        .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
        .collect();
    for _ in 0..50 {
        tx.send(loud.clone()).unwrap();
    }
    for _ in 0..if ended { 150 } else { 0 } {
        tx.send(vec![0; 320]).unwrap();
    }
    std::mem::forget(tx);
    rx
}

fn heard() -> AudioClip {
    AudioClip {
        samples: vec![500; 16_000],
        sample_rate: 16_000,
    }
}

async fn until(what: &str, done: impl Fn() -> bool) {
    let wait = async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), wait)
        .await
        .unwrap_or_else(|_| panic!("{what} did not happen"));
}

/// The wake word, then what he says on `mic`.
fn wake(r: &Rig, mut mic: Mic) -> JoinHandle<()> {
    let (voice, coordinator) = (r.voice.clone(), r.coordinator.clone());
    tokio::spawn(async move {
        voice
            .wake_command(&mut mic, Vec::new(), heard(), "juniper", 0.95, &coordinator)
            .await;
    })
}

/// He speaks in the follow-up window; `model` says it was meant for us after
/// `check`.
fn follow_up(r: &Rig, mut mic: Mic, check: Duration) -> JoinHandle<()> {
    r.voice.open_follow_up();
    let (voice, coordinator) = (r.voice.clone(), r.coordinator.clone());
    tokio::spawn(async move {
        let model = MockModel::new([r#"{"to_assistant": true}"#]).delayed(check);
        voice
            .follow_up(&mut mic, Vec::new(), &coordinator, &model)
            .await;
    })
}

fn prompts(r: &mut Rig) -> Vec<String> {
    let mut prompts = Vec::new();
    while let Ok(e) = r.events.try_recv() {
        if let AgentEvent::Started { prompt, .. } = e {
            prompts.push(prompt);
        }
    }
    prompts
}

/// Stop now, while `listening` is under way: it ends at once, and whatever the
/// engines still answer leads to nothing.
async fn stop_ends(r: &mut Rig, listening: JoinHandle<()>) {
    prompts(r);
    while r.ui.try_recv().is_ok() {}
    let tones = r.sounds.tones().len();
    let ended = r.voice.stop();
    assert_eq!(*r.voice.shown.lock().unwrap(), VoiceState::Armed);
    r.ears.let_go.add_permits(10);
    let freed = tokio::time::timeout(Duration::from_millis(500), listening).await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(prompts(r), Vec::<String>::new(), "nothing becomes a turn");
    let mut shown = Vec::new();
    while let Ok(e) = r.ui.try_recv() {
        shown.push(e);
    }
    assert!(
        shown
            .iter()
            .all(|e| matches!(e, UiEvent::Voice(VoiceState::Armed))),
        "only the resting state is shown after Stop: {shown:?}"
    );
    assert!(!shown.is_empty(), "the resting state is shown");
    assert_eq!(r.sounds.tones().len(), tones, "no tone of the listening");
    assert_eq!(
        r.not_caught.load(Ordering::SeqCst),
        0,
        "a Stop is not speech that was not understood"
    );
    assert!(
        !r.voice.is_hearing_him(),
        "our lines no longer wait for him"
    );
    freed.expect("the loop is free for the wake word").unwrap();
    assert!(ended.listening, "Stop says it ended the listening");
}

#[tokio::test]
async fn stop_ends_a_follow_up_being_recorded() {
    let mut r = rig(&["and then I misspoke"], 0, true);
    let task = follow_up(&r, speech(false), Duration::ZERO);
    until("listening", || r.voice.is_hearing_him()).await;
    stop_ends(&mut r, task).await;
}

#[tokio::test]
async fn stop_ends_a_follow_up_being_transcribed() {
    let mut r = rig(&["open the garage"], 0, true);
    Arc::get_mut(&mut r.voice).unwrap().judge = None;
    let task = follow_up(&r, speech(true), Duration::ZERO);
    let ears = r.ears.clone();
    until("the speech to text", || {
        ears.calls.load(Ordering::SeqCst) == 1
    })
    .await;
    stop_ends(&mut r, task).await;
}

#[tokio::test]
async fn stop_ends_the_check_whether_a_follow_up_was_for_us() {
    let mut r = rig(&["open the garage."], 1, true);
    // No turn check here: the words are whole, only "was that for me?" runs.
    Arc::get_mut(&mut r.voice).unwrap().judge = None;
    let task = follow_up(&r, speech(true), Duration::from_millis(600));
    let ears = r.ears.clone();
    until("the transcript", || ears.let_go.available_permits() == 0).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    stop_ends(&mut r, task).await;
}

#[tokio::test]
async fn stop_ends_a_command_being_recorded() {
    let mut r = rig(&["Juniper, open my"], 0, true);
    let task = wake(&r, speech(false));
    until("listening", || r.voice.is_hearing_him()).await;
    stop_ends(&mut r, task).await;
}

#[tokio::test]
async fn stop_drops_the_transcript_of_a_command() {
    let mut r = rig(&["Juniper, open my email"], 0, true);
    Arc::get_mut(&mut r.voice).unwrap().judge = None;
    let task = wake(&r, speech(true));
    let ears = r.ears.clone();
    until("the speech to text", || {
        ears.calls.load(Ordering::SeqCst) == 1
    })
    .await;
    stop_ends(&mut r, task).await;
}

#[tokio::test]
async fn stop_ends_the_turn_check() {
    let mut r = rig(&["Juniper, open my email"], 1, false);
    let task = wake(&r, speech(true));
    let check = r.check.clone();
    until("the turn check", || check.calls.load(Ordering::SeqCst) == 1).await;
    stop_ends(&mut r, task).await;
}

/// "That may be unfinished; listening 4000 ms more".
#[tokio::test]
async fn stop_ends_the_wait_for_the_rest_of_a_command() {
    let mut r = rig(&["Juniper, open my email"], 1, true);
    Arc::get_mut(&mut r.voice)
        .unwrap()
        .cfg
        .voice
        .thinking_pause_ms = 900;
    let task = wake(&r, speech(true));
    let check = r.check.clone();
    until("the turn check", || check.calls.load(Ordering::SeqCst) == 1).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    stop_ends(&mut r, task).await;
}

#[tokio::test]
async fn stop_ends_the_check_of_a_doubtful_wake_word() {
    let mut r = rig(&["Juniper, open my email"], 10, true);
    let verifier = Arc::new(Ears {
        words: Mutex::new(vec!["Juniper"]),
        calls: AtomicUsize::new(0),
        let_go: Semaphore::new(0),
    });
    Arc::get_mut(&mut r.voice).unwrap().verifier = Some(verifier.clone());
    let (voice, coordinator) = (r.voice.clone(), r.coordinator.clone());
    let task = tokio::spawn(async move {
        voice
            .wake_command(
                &mut speech(true),
                Vec::new(),
                heard(),
                "juniper",
                0.5,
                &coordinator,
            )
            .await;
    });
    until("the check", || verifier.calls.load(Ordering::SeqCst) == 1).await;
    let late = verifier.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        late.let_go.add_permits(1);
    });
    stop_ends(&mut r, task).await;
}

#[tokio::test]
async fn stop_ends_him_going_on_after_a_command() {
    let mut r = rig(&["from Bob"], 0, true);
    Arc::get_mut(&mut r.voice).unwrap().judge = None;
    r.voice
        .take_command(listen::Heard::Text("open my email".into()), &r.coordinator)
        .await;
    until("the turn", || r.coordinator.foreground_running()).await;
    let (voice, coordinator) = (r.voice.clone(), r.coordinator.clone());
    let task = tokio::spawn(async move {
        voice
            .carry_on(&mut speech(true), Vec::new(), &coordinator)
            .await;
    });
    let ears = r.ears.clone();
    until("the speech to text", || {
        ears.calls.load(Ordering::SeqCst) == 1
    })
    .await;
    stop_ends(&mut r, task).await;
}

/// Stop, and at once the wake word again: only the new command is taken.
#[tokio::test]
async fn the_wake_word_right_after_a_stop_is_taken() {
    let mut r = rig(&["Juniper, open my email"], 0, true);
    Arc::get_mut(&mut r.voice).unwrap().judge = None;
    let first = wake(&r, speech(false));
    until("listening", || r.voice.is_hearing_him()).await;
    r.voice.stop();
    r.ears.let_go.add_permits(10);
    let second = wake(&r, speech(true));
    tokio::time::timeout(Duration::from_secs(5), second)
        .await
        .expect("the new command is heard")
        .unwrap();
    until("the turn", || r.coordinator.foreground_running()).await;
    assert_eq!(prompts(&mut r), ["open my email"]);
    assert!(
        tokio::time::timeout(Duration::from_millis(500), first)
            .await
            .is_ok(),
        "the stopped one is over"
    );
}

#[tokio::test]
async fn stop_says_what_it_ended() {
    let r = rig(&[], 0, true);
    assert_eq!(r.voice.stop(), Silenced::default(), "at rest: nothing");
    r.voice.open_follow_up();
    let window = Silenced {
        listening: true,
        ..Silenced::default()
    };
    assert_eq!(r.voice.stop(), window, "the open follow-up window");
    r.voice.talking.store(true, Ordering::SeqCst);
    let line = Silenced {
        speech: true,
        ..Silenced::default()
    };
    assert_eq!(r.voice.stop(), line, "a line being said");
}

/// "No, wait, stop" as he goes on after a command: everything stops the Stop
/// key's way, cards and pill too, so the session is told instead.
#[tokio::test]
async fn a_stop_said_as_he_goes_on_is_the_sessions() {
    let mut r = rig(&["no, wait, stop"], 1, true);
    Arc::get_mut(&mut r.voice).unwrap().judge = None;
    let told = Arc::new(AtomicUsize::new(0));
    let count = told.clone();
    r.voice.on_spoken_stop(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    r.voice
        .take_command(listen::Heard::Text("open my email".into()), &r.coordinator)
        .await;
    until("the turn", || r.coordinator.foreground_running()).await;
    r.voice
        .carry_on(&mut speech(true), Vec::new(), &r.coordinator)
        .await;
    assert_eq!(told.load(Ordering::SeqCst), 1);
}
