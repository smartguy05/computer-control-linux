//! His own sentences about the task the assistant took to the background, in
//! the running session (the owner's report, 2026-12-24: "I told it to stop the
//! background task but it didn't seem to acknowledge it"): acted on in code,
//! with a short line, never sent to the model.

mod common;

use cc_assistant::voice::RecordingSounds;
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ConfirmPolicy, VoiceMode};
use cc_core::workers::is_background;
use common::approve::eventually;
use common::{Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const HIS: &str = "download the free BSD ISO";
const HERE: &str = "Actually do that here instead of the background.";
const START: &str = r#"{"action":"tool","name":"background","args":{"request":"Download the FreeBSD ISO","title":"download the free BSD ISO"}}"#;
const LINE: &str = "I'll download the free BSD ISO and tell you when it's ready.";
const DONE: &str = r#"{"action":"done","message":"All done."}"#;
const STOPPED: [&str; 2] = [
    "Okay, I stopped that.",
    "Okay, I stopped your background task.",
];

/// The session just after its one line, the task at work.
async fn told() -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        replies: vec![START, START, START, DONE, DONE],
        control: true,
        back: true,
        voice: Some(VoiceMode::Pipeline),
        confirm: Some(ConfirmPolicy::Risky),
        sounds: Some(sounds.clone()),
        focused: Some(("Files", "Documents")),
        model_delay: Duration::from_millis(400),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(HIS.into()));
    s.agent(
        "the background task",
        |e| matches!(e, AgentEvent::Started { worker, .. } if is_background(*worker)),
    )
    .await;
    eventually("the line", || sounds.lines().iter().any(|l| l == LINE)).await;
    (s, sounds)
}

#[tokio::test(flavor = "multi_thread")]
async fn his_sentence_brings_the_task_to_his_screen() {
    let (s, _) = told().await;
    s.send(UiCommand::Submit(HERE.into()));
    let e = s
        .agent("a turn on his screen", |e| {
            matches!(e, AgentEvent::Started { worker: 0, .. })
        })
        .await;
    // The task itself, not his sentence as a request of its own.
    let AgentEvent::Started { prompt, .. } = &e else {
        unreachable!()
    };
    assert!(prompt.starts_with(HIS), "{prompt}");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn telling_it_to_stop_is_acknowledged_and_no_request() {
    for said in [
        "stop that download",
        "actually, stop doing that",
        "can you cancel that please",
        "Actually, stop the background task.",
    ] {
        let (s, sounds) = told().await;
        s.send(UiCommand::Submit(said.into()));
        eventually("a short line", || {
            sounds.lines().iter().any(|l| STOPPED.contains(&l.as_str()))
        })
        .await;
        let quiet = s
            .none_within(500, |e| {
                matches!(e, UiEvent::Agent(AgentEvent::Started { worker: 0, .. }))
            })
            .await;
        assert!(quiet, "{said}: it became a request");
        s.quit().await;
    }
}

/// The model has a way to stop a task, so it needs no button of the app's.
#[tokio::test(flavor = "multi_thread")]
async fn the_assistant_he_talks_to_has_the_tool_and_a_task_has_not() {
    let (s, _) = told().await;
    eventually("the task's model call", || {
        s.model.requests.lock().unwrap().len() > 1
    })
    .await;
    let systems: Vec<String> = {
        let requests = s.model.requests.lock().unwrap();
        requests.iter().map(|r| r.system.clone()).collect()
    };
    assert!(systems[0].contains("- background_tasks: "), "his assistant");
    assert!(systems[1].contains("BACKGROUND TASK"));
    assert!(!systems[1].contains("- background_tasks: "), "the task");
    s.quit().await;
}

const PAY: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Pay now"}"#;
const STOP: &str =
    r#"{"action":"tool","name":"background_tasks","args":{"action":"stop","task":1}}"#;

/// Stopped by the tool, the task's open card goes with it, its question falls
/// silent and nothing more is said of it.
#[tokio::test(flavor = "multi_thread")]
async fn the_tool_ends_the_task_and_its_open_card() {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        replies: vec![PAY, STOP, DONE, DONE, DONE],
        control: true,
        back: true,
        voice: Some(VoiceMode::Pipeline),
        confirm: Some(ConfirmPolicy::Risky),
        sounds: Some(sounds.clone()),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "in the background, renew the site".into(),
    ));
    s.until(
        "the background review",
        |e| matches!(e, UiEvent::Review { worker, .. } if is_background(*worker)),
    )
    .await;
    // More than a stop, so it is a request for the model.
    let said = "tell me the time and please cancel the background task";
    s.send(UiCommand::Submit(said.into()));
    s.agent(
        "the task ending",
        |e| matches!(e, AgentEvent::Finished { worker } if is_background(*worker)),
    )
    .await;
    eventually("the answer", || {
        sounds.lines().iter().any(|l| l == "All done.")
    })
    .await;
    let requests = s.model.requests.lock().unwrap().len();
    assert_eq!(requests, 3, "the task went no further than its card");
    let more = |l: &String| l.contains("background task") && l.contains("stopped");
    assert!(!sounds.lines().iter().any(more), "{:?}", sounds.lines());
    s.quit().await;
}
