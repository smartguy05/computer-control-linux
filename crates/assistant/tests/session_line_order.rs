//! What he hears about one request comes in an order that makes sense, however
//! the tasks that say it are scheduled: first that it is done in the background,
//! then anything of that task, and never a promise after its end. Each test
//! makes the interleaving that gave the wrong order itself (`common::gate`).

mod common;

use async_trait::async_trait;
use cc_assistant::approve::{Heard, Hearing, Played};
use cc_assistant::voice::{RecordingSounds, Sound, Sounds};
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ApproveBy, ConfirmPolicy, ProviderKind, VoiceMode};
use cc_core::session::Decision;
use cc_core::testing::MockTracker;
use cc_core::workers::BACKGROUND_BASE;
use common::approve::eventually;
use common::gate::{Gate, give_it_time};
use common::{Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const FIND: &str = "find and download the latest FreeBSD ISO";
const START: &str = r#"{"action":"tool","name":"background","args":{"request":"x","title":"find and download the latest FreeBSD ISO"}}"#;
const LINE: &str = "I'll find and download the latest FreeBSD ISO and tell you when it's ready.";
const DONE: &str = r#"{"action":"done","message":"All done."}"#;
const DOWNLOAD: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Download"}"#;
const FERRIES: &str = "in the background, look up the ferry times";

fn session(setup: Setup, sounds: &Arc<RecordingSounds>) -> Running {
    start(Setup {
        control: true,
        back: true,
        voice: Some(VoiceMode::Pipeline),
        confirm: setup.confirm.or(Some(ConfirmPolicy::Never)),
        sounds: Some(sounds.clone()),
        focused: Some(("Files", "Documents")),
        ..setup
    })
}

/// Where the first line that `is` one comes.
fn at(sounds: &RecordingSounds, is: impl Fn(&str) -> bool) -> Option<usize> {
    sounds.lines().iter().position(|l| is(l))
}

fn promises(line: &str) -> bool {
    line.contains("tell you when it's ready")
}

/// The task was handed over while the turn that did so had not said it yet: all
/// of it could be over by then.
#[tokio::test(flavor = "multi_thread")]
async fn the_promise_comes_before_anything_its_task_says() {
    let cases: [(&str, bool, Vec<&'static str>, Vec<&str>); 3] = [
        (
            "the back desk does not start",
            true,
            vec![START, DONE],
            vec![LINE, "I'll do that on your screen instead.", "All done."],
        ),
        (
            "it is done at once",
            false,
            vec![START, DONE],
            vec![LINE, "All done."],
        ),
        (
            "it fails at once",
            false,
            vec![START],
            vec![LINE, "Sorry, your background task couldn't finish."],
        ),
    ];
    for (case, back_broken, replies, want) in cases {
        let sounds = Arc::new(RecordingSounds::default());
        let heard = sounds.clone();
        let setup = Setup {
            replies,
            back_broken,
            late_tool: Some(Arc::new(move || !heard.lines().is_empty())),
            ..Setup::default()
        };
        let s = session(setup, &sounds);
        s.send(UiCommand::Submit(FIND.into()));
        eventually(case, || sounds.lines().len() >= want.len()).await;
        assert_eq!(sounds.lines(), want, "{case}");
        s.quit().await;
    }
}

/// He says "never mind" while the event with the promise still waits behind the
/// back desk: once he heard that it was stopped, nothing promises it.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_promised_after_he_called_it_off() {
    let (sounds, gate) = (Arc::new(RecordingSounds::default()), Gate::closed(true));
    let setup = Setup {
        replies: vec![START, DONE],
        gate: Some(gate.clone()),
        ..Setup::default()
    };
    let s = session(setup, &sounds);
    s.send(UiCommand::Submit(FERRIES.into()));
    eventually("the first task", || gate.reached()).await;
    s.send(UiCommand::Submit(FIND.into()));
    s.until("the second one queued", |e| {
        matches!(e, UiEvent::Background(2))
    })
    .await;
    let stopped = |l: &str| l == "Okay, I stopped that.";
    s.send(UiCommand::Submit("never mind".into()));
    give_it_time(|| at(&sounds, stopped).is_some()).await;
    gate.open();
    // The first task's end comes after everything of his second request.
    eventually("the first task's end", || {
        at(&sounds, |l| l == "All done.").is_some() && at(&sounds, stopped).is_some()
    })
    .await;
    let (promise, stop) = (at(&sounds, promises), at(&sounds, stopped));
    assert!(promise < stop, "{:?}", sounds.lines());
    s.quit().await;
}

/// The same for a task he put there himself, stopped as it begins.
#[tokio::test(flavor = "multi_thread")]
async fn nobody_works_on_it_after_he_stopped_it() {
    let (sounds, gate) = (Arc::new(RecordingSounds::default()), Gate::closed(true));
    let setup = Setup {
        replies: vec![DONE],
        gate: Some(gate.clone()),
        ..Setup::default()
    };
    let s = session(setup, &sounds);
    s.send(UiCommand::Submit(FERRIES.into()));
    eventually("the task", || gate.reached()).await;
    let stopped = |l: &str| l == "Okay, I stopped your background task.";
    s.send(UiCommand::Submit("stop the background task".into()));
    give_it_time(|| at(&sounds, stopped).is_some()).await;
    gate.open();
    s.agent("its end", |e| {
        *e == AgentEvent::Finished {
            worker: BACKGROUND_BASE,
        }
    })
    .await;
    eventually("the confirmation", || at(&sounds, stopped).is_some()).await;
    let working = at(&sounds, |l| l.contains("working on that"));
    assert!(working < at(&sounds, stopped), "{:?}", sounds.lines());
    s.quit().await;
}

/// A step's question goes to the voice from the task itself, past the events:
/// it still waits until he heard which task that is.
#[tokio::test(flavor = "multi_thread")]
async fn a_task_asks_nothing_before_he_knows_of_it() {
    let (sounds, gate) = (Arc::new(RecordingSounds::default()), Gate::closed(false));
    let setup = Setup {
        replies: vec![DONE, START, DOWNLOAD, DONE],
        confirm: Some(ConfirmPolicy::Risky),
        gate: Some(gate.clone()),
        ..Setup::default()
    };
    let s = session(setup, &sounds);
    // Its task ends at once; the events wait where it began.
    s.send(UiCommand::Submit(FERRIES.into()));
    eventually("the first task", || gate.reached() && s.model.calls() == 1).await;
    s.send(UiCommand::Submit(
        "look up the latest FreeBSD release".into(),
    ));
    s.until("the question", |e| matches!(e, UiEvent::Review { .. }))
        .await;
    let asks = |l: &str| l.contains('?');
    give_it_time(|| at(&sounds, asks).is_some()).await;
    gate.open();
    eventually("both lines", || {
        at(&sounds, promises).is_some() && at(&sounds, asks).is_some()
    })
    .await;
    assert!(
        at(&sounds, promises) < at(&sounds, asks),
        "{:?}",
        sounds.lines()
    );
    s.quit().await;
}

/// He presses Stop when the back desk has failed and he does not know yet:
/// nothing runs on his screen after the Stop, and nothing says it will.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_before_he_hears_of_the_failure_leaves_nothing_to_run() {
    for (case, stop, heard) in [
        ("the Stop key", UiCommand::StopAll, None),
        (
            "never mind",
            UiCommand::Submit("never mind".into()),
            Some("Okay, I stopped that."),
        ),
    ] {
        let (sounds, gate) = (Arc::new(RecordingSounds::default()), Gate::closed(false));
        let setup = Setup {
            replies: vec![START, DONE],
            back_broken: true,
            gate: Some(gate.clone()),
            ..Setup::default()
        };
        let s = session(setup, &sounds);
        s.send(UiCommand::Submit(FIND.into()));
        // The events wait where the task began; it has failed meanwhile.
        eventually(case, || gate.reached() && gate.looked()).await;
        s.send(stop);
        match heard {
            Some(line) => eventually(case, || at(&sounds, |l| l == line).is_some()).await,
            None => {
                s.until(case, |e| matches!(e, UiEvent::Stopped(_))).await;
            }
        }
        gate.open();
        s.agent(
            "the task's end",
            |e| matches!(e, AgentEvent::Finished { worker } if *worker != 0),
        )
        .await;
        let mut want = vec![LINE];
        want.extend(heard);
        assert_eq!(sounds.lines(), want, "{case}");
        assert_eq!(s.model.calls(), 1, "{case}: nothing ran on his screen");
        s.quit().await;
    }
}

/// The step's own line comes before the question about it, also while the
/// events wait behind the back desk.
#[tokio::test(flavor = "multi_thread")]
async fn a_step_is_asked_about_after_what_it_says() {
    const SEND: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Send","say":"Sending your letter.","review":true}"#;
    let (sounds, gate) = (Arc::new(RecordingSounds::default()), Gate::closed(true));
    let setup = Setup {
        replies: vec![SEND, DONE],
        confirm: Some(ConfirmPolicy::Risky),
        approve_by: ApproveBy::Voice,
        own_hearing: Some(Arc::new(Heeding(sounds.clone()))),
        gate: Some(gate.clone()),
        ..Setup::default()
    };
    let s = session(setup, &sounds);
    s.send(UiCommand::Submit(FERRIES.into()));
    eventually("the background task", || gate.reached()).await;
    s.send(UiCommand::Submit("send my letter".into()));
    let asks = |l: &str| l.contains('?');
    // The question is captioned as the step is asked about.
    s.until(
        "the caption",
        |e| matches!(e, UiEvent::Notice(n) if n.contains('?')),
    )
    .await;
    give_it_time(|| at(&sounds, asks).is_some()).await;
    gate.open();
    eventually("the question", || at(&sounds, asks).is_some()).await;
    let says = at(&sounds, |l| l == "Sending your letter.");
    assert!(
        says.is_some() && says < at(&sounds, asks),
        "{:?}",
        sounds.lines()
    );
    s.quit().await;
}

/// A turn's end takes the cards still up with it: the card of his next request
/// goes up after that end was told, also while the events wait.
#[tokio::test(flavor = "multi_thread")]
async fn a_card_goes_up_after_the_turn_before_it_ended() {
    let (sounds, gate) = (Arc::new(RecordingSounds::default()), Gate::closed(true));
    let setup = Setup {
        replies: vec![DONE, common::RISKY, DONE],
        confirm: Some(ConfirmPolicy::Risky),
        gate: Some(gate.clone()),
        ..Setup::default()
    };
    let s = session(setup, &sounds);
    s.send(UiCommand::Submit(FERRIES.into()));
    eventually("the background task", || gate.reached()).await;
    s.send(UiCommand::Submit("open my letters".into()));
    eventually("the first turn", || s.model.calls() == 1).await;
    s.send(UiCommand::Submit("answer the last one".into()));
    eventually("the second turn", || s.model.calls() == 2).await;
    let card = |e: &UiEvent| matches!(e, UiEvent::Review { worker: 0, .. });
    assert!(s.none_within(500, card).await, "the first end is not told");
    gate.open();
    s.agent("the first end", |e| {
        *e == AgentEvent::Finished { worker: 0 }
    })
    .await;
    s.until("the card", card).await;
    s.quit().await;
}

/// He skips a step, asks for the same again, and the model plans the very same
/// step: its card still waits for the end of the turn before.
#[tokio::test(flavor = "multi_thread")]
async fn the_card_of_the_same_step_again_waits_as_well() {
    let (sounds, gate) = (Arc::new(RecordingSounds::default()), Gate::closed(true));
    let setup = Setup {
        replies: vec![common::RISKY, DONE, common::RISKY, DONE],
        confirm: Some(ConfirmPolicy::Risky),
        gate: Some(gate.clone()),
        ..Setup::default()
    };
    let s = session(setup, &sounds);
    let card = |e: &UiEvent| matches!(e, UiEvent::Review { worker: 0, .. });
    s.send(UiCommand::Submit("send my letter".into()));
    let UiEvent::Review { id, .. } = s.until("the first card", card).await else {
        unreachable!()
    };
    s.send(UiCommand::Submit(FERRIES.into()));
    eventually("the background task", || gate.reached()).await;
    let decision = Decision::Skip;
    s.send(UiCommand::Confirm { id, decision });
    eventually("the first turn", || s.model.calls() == 2).await;
    s.send(UiCommand::Submit("send my letter".into()));
    eventually("the second turn", || s.model.calls() == 3).await;
    assert!(s.none_within(500, card).await, "the first end is not told");
    gate.open();
    s.agent("the first end", |e| {
        *e == AgentEvent::Finished { worker: 0 }
    })
    .await;
    s.until("the card", card).await;
    s.quit().await;
}

/// Questions in the same record as the other lines; nobody answers them.
struct Heeding(Arc<RecordingSounds>);

#[async_trait]
impl Hearing for Heeding {
    async fn say(&self, line: &str) -> Played {
        self.0.heard(Sound::Line(line.into()));
        Played::Whole
    }
    async fn listen(&self, _window: Duration) -> Heard {
        Heard::Nothing
    }
    fn stopped(&self) {}
}

/// "Okay." to his no, then whether to report the problem. One worker thread:
/// there the task spawned last runs first, every time.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn his_no_is_answered_before_a_report_is_offered() {
    const LOOK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Next"}"#;
    let sounds = Arc::new(RecordingSounds::default());
    let setup = Setup {
        replies: vec![LOOK, LOOK],
        report: true,
        tracker: Some(Arc::new(MockTracker::new())),
        own_hearing: Some(Arc::new(Heeding(sounds.clone()))),
        tweak: Some(|cfg| {
            cfg.control.max_steps = 1;
            // A local one, only offered and never asked: he says no.
            cfg.model.provider = ProviderKind::OpenAi;
            cfg.model.endpoint = "http://127.0.0.1:9/v1".into();
            cfg.model.escalate_model = "stronger".into();
        }),
        ..Setup::default()
    };
    let s = session(setup, &sounds);
    let retry = |l: &String| l.contains("stronger model?");
    for (n, request) in ["open my letters", "show my photos"].iter().enumerate() {
        s.send(UiCommand::Submit(request.to_string()));
        s.agent("the turn ending", |e| {
            *e == AgentEvent::Finished { worker: 0 }
        })
        .await;
        eventually("the retry offer", || {
            sounds.lines().iter().filter(|l| retry(l)).count() == n + 1
        })
        .await;
    }
    s.send(UiCommand::Submit("no".into()));
    let (okay, offer) = (|l: &str| l == "Okay.", |l: &str| l.contains("Anthony"));
    eventually("both lines", || {
        at(&sounds, okay).is_some() && at(&sounds, offer).is_some()
    })
    .await;
    assert!(
        at(&sounds, okay) < at(&sounds, offer),
        "{:?}",
        sounds.lines()
    );
    s.quit().await;
}
