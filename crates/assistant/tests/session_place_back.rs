//! What becomes of a task the assistant took to the background by itself when
//! he wants it back or not at all, and where the back desk cannot run it.

mod common;

use cc_assistant::voice::RecordingSounds;
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ConfirmPolicy, VoiceMode};
use cc_core::testing::BackCall;
use cc_core::workers::is_background;
use common::approve::eventually;
use common::{Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const FIND: &str = "find and download the latest FreeBSD ISO";
const START: &str = r#"{"action":"tool","name":"background","args":{"request":"x","title":"find and download the latest FreeBSD ISO"}}"#;
const LINE: &str = "I'll find and download the latest FreeBSD ISO and tell you when it's ready.";
const DONE: &str = r#"{"action":"done","message":"All done."}"#;
const DOWNLOAD: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Download"}"#;

fn session(setup: Setup) -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        control: true,
        back: true,
        voice: Some(VoiceMode::Pipeline),
        confirm: setup.confirm.or(Some(ConfirmPolicy::Never)),
        sounds: Some(sounds.clone()),
        focused: Some(("Files", "Documents")),
        ..setup
    });
    (s, sounds)
}

fn said(sounds: &RecordingSounds, line: &str) -> bool {
    sounds.lines().iter().any(|l| l == line)
}

/// His request, taken to the background, with its line said.
async fn chosen(s: &Running, sounds: &RecordingSounds) {
    s.send(UiCommand::Submit(FIND.into()));
    s.agent(
        "the background task",
        |e| matches!(e, AgentEvent::Started { worker, .. } if is_background(*worker)),
    )
    .await;
    eventually("the line", || said(sounds, LINE)).await;
}

async fn released(s: &Running) {
    eventually("the back desk let go", || {
        s.back.calls().contains(&BackCall::ReleaseTask)
    })
    .await;
    assert!(!s.back.calls().contains(&BackCall::FinishTask));
}

/// What the task began must not go on beside his own turn: its browser would
/// download the same file twice.
#[tokio::test(flavor = "multi_thread")]
async fn bringing_it_here_closes_what_it_opened() {
    let (s, sounds) = session(Setup {
        replies: vec![START, DONE, DONE],
        model_delay: Duration::from_millis(300),
        ..Setup::default()
    });
    chosen(&s, &sounds).await;
    s.send(UiCommand::Submit("no, download it here".into()));
    s.agent(
        "the request on his screen",
        |e| matches!(e, AgentEvent::Started { worker: 0, prompt } if prompt.contains(FIND)),
    )
    .await;
    released(&s).await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plain_no_stops_it_and_says_so_once() {
    for no in ["no, cancel that", "never mind", "stop"] {
        let (s, sounds) = session(Setup {
            replies: vec![START, DONE, DONE],
            model_delay: Duration::from_millis(300),
            ..Setup::default()
        });
        chosen(&s, &sounds).await;
        s.send(UiCommand::Submit(no.into()));
        released(&s).await;
        eventually("the confirmation", || {
            said(&sounds, "Okay, I stopped that.")
        })
        .await;
        let turn = |e: &UiEvent| matches!(e, UiEvent::Agent(AgentEvent::Reply { text, .. }) if !text.is_empty());
        assert!(s.none_within(500, turn).await, "{no}: nothing else runs");
        assert_eq!(sounds.lines(), [LINE, "Okay, I stopped that."], "{no}");
        s.quit().await;
    }
}

/// The Stop key right after its line stops it too; later, he is told it goes on.
#[tokio::test(flavor = "multi_thread")]
async fn the_stop_key_never_leaves_it_running_unsaid() {
    let (s, sounds) = session(Setup {
        replies: vec![START, DONE],
        model_delay: Duration::from_millis(300),
        ..Setup::default()
    });
    chosen(&s, &sounds).await;
    s.send(UiCommand::StopAll);
    released(&s).await;
    assert!(!sounds.lines().iter().any(|l| l.contains("still running")));
    s.quit().await;

    // Asked for something else since: the step that waits is not his concern.
    let (s, sounds) = session(Setup {
        replies: vec![
            START,
            DOWNLOAD,
            r#"{"action":"done","message":"Which one do you mean?"}"#,
        ],
        confirm: Some(ConfirmPolicy::Risky),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "look up the latest FreeBSD release".into(),
    ));
    s.until("the question", |e| matches!(e, UiEvent::Review { .. }))
        .await;
    s.send(UiCommand::Submit("what is two plus two".into()));
    // Its own: the task's card may come before the end of the turn before.
    s.agent(
        "the answer",
        |e| matches!(e, AgentEvent::Reply { worker: 0, text } if text.contains("Which one")),
    )
    .await;
    s.agent("its end", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    s.send(UiCommand::StopAll);
    eventually("what goes on", || {
        sounds.lines().iter().any(|l| l.contains("still running"))
    })
    .await;
    s.quit().await;
}

/// Without gnome-shell or a browser nothing is chosen, as without a back desk.
#[tokio::test(flavor = "multi_thread")]
async fn a_back_desk_that_cannot_run_is_never_chosen() {
    let (s, sounds) = session(Setup {
        replies: vec![START, DONE],
        back_missing: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit(FIND.into()));
    s.agent("the end", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    eventually("the answer", || said(&sounds, "All done.")).await;
    assert!(!said(&sounds, LINE));
    let system = s.model.requests.lock().unwrap()[0].system.clone();
    assert!(!system.contains("WHERE TO DO IT"));
    s.quit().await;
}

/// It did not start after all: the request runs on his screen, he hears so,
/// and never that it failed.
#[tokio::test(flavor = "multi_thread")]
async fn a_back_desk_that_does_not_start_hands_the_request_back() {
    let (s, sounds) = session(Setup {
        replies: vec![START, DONE, START, DONE],
        back_broken: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit(FIND.into()));
    eventually("the answer", || said(&sounds, "All done.")).await;
    let instead = "I'll do that on your screen instead.";
    assert_eq!(sounds.lines(), [LINE, instead, "All done."]);
    // The next request does not try again.
    s.send(UiCommand::Submit(FIND.into()));
    eventually("the next answer", || {
        sounds.lines().iter().filter(|l| *l == "All done.").count() == 2
    })
    .await;
    assert_eq!(sounds.lines().iter().filter(|l| *l == LINE).count(), 1);
    s.quit().await;
}

/// Behind a step that waits for his answer a task might never start, so the
/// next request is done at once on his screen.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_chosen_behind_an_open_question() {
    let (s, sounds) = session(Setup {
        replies: vec![START, DOWNLOAD, START, DONE],
        confirm: Some(ConfirmPolicy::Risky),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "look up the latest FreeBSD release".into(),
    ));
    s.until("the question", |e| matches!(e, UiEvent::Review { .. }))
        .await;
    s.send(UiCommand::Submit(
        "look up the library's opening hours".into(),
    ));
    eventually("the answer", || said(&sounds, "All done.")).await;
    let promised = |l: &&String| l.contains("tell you when it's ready");
    assert_eq!(sounds.lines().iter().filter(promised).count(), 1);
    s.quit().await;
}

/// The back desk refuses the apps he is signed in to; the model is told before it
/// tries.
#[test]
fn both_prompts_say_that_his_accounts_are_out_of_reach() {
    let templates = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/src/prompt/templates/");
    for name in ["place.md", "background.md"] {
        let text = std::fs::read_to_string(format!("{templates}{name}")).unwrap();
        assert!(text.contains("mail, chat"), "{name}");
    }
}
