//! A background request survives a clarifying question (B3, the owner: "Do you
//! mean FreeBSD?" / "yes" / "I'll do this today at 7:06 PM: …"): the task
//! starts in the background at once, with the usual short line, and nothing
//! long is read out.

mod common;

use cc_assistant::UiCommand;
use cc_assistant::voice::RecordingSounds;
use cc_core::AgentEvent;
use cc_core::config::VoiceMode;
use cc_core::workers::is_background;
use common::approve::eventually;
use common::{Running, Setup, start};
use std::sync::Arc;

/// His words, as they were heard.
const ASKED: &str = "ChatGPT, open the, find the free BDS Linux distribution ISO and download \
                     that in the background for me. Put it in the Downloads folder.";
const QUESTION: &str = r#"{"action":"done","message":"Do you mean FreeBSD?"}"#;
/// The task as the model wrote it that day.
const TASK: &str = "Find the latest stable production release of FreeBSD on the official \
                    freebsd.org website and download its 64-bit amd64 disc1 installation ISO \
                    (uncompressed .iso) from the official FreeBSD download server to ~/Downloads.";
const START: &str = r#"{"action":"tool","name":"background","args":{"request":"Find the latest stable production release of FreeBSD on the official freebsd.org website and download its 64-bit amd64 disc1 installation ISO (uncompressed .iso) from the official FreeBSD download server to ~/Downloads."}}"#;
const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"I downloaded FreeBSD.","title":"FreeBSD"}}"#;
const WORKING: &str = "Okay, I'm working on that in the background.";

fn session(replies: Vec<&'static str>, back: bool, voice: bool) -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        replies,
        control: true,
        back,
        voice: voice.then_some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..Setup::default()
    });
    (s, sounds)
}

async fn finished(s: &Running, worker: usize) {
    s.agent(
        "the turn ending",
        |e| matches!(e, AgentEvent::Finished { worker: w } if *w == worker),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn yes_to_the_question_starts_the_task_in_the_background_at_once() {
    let (s, sounds) = session(vec![QUESTION, START, HAND_OFF], true, true);
    s.send(UiCommand::Submit(ASKED.into()));
    finished(&s, 0).await;
    s.send(UiCommand::Submit("yes".into()));
    let started = s
        .agent(
            "the background task",
            |e| matches!(e, AgentEvent::Started { worker, .. } if is_background(*worker)),
        )
        .await;
    let AgentEvent::Started { worker, prompt } = started else {
        unreachable!()
    };
    // The panel shows the whole task.
    assert_eq!(prompt, TASK);
    s.agent("the end", |e| *e == AgentEvent::Finished { worker })
        .await;
    let end = "I downloaded FreeBSD.";
    eventually("the end said", || sounds.lines().iter().any(|l| l == end)).await;
    let mut lines = sounds.lines();
    lines.sort();
    let mut want = vec!["Do you mean FreeBSD?", WORKING, end];
    want.sort_unstable();
    assert_eq!(lines, want, "nothing else is said");
    s.quit().await;
}

/// The step's message tells the model where the request goes, also in the
/// answer to its question; a request that never said so gets no such note.
#[tokio::test(flavor = "multi_thread")]
async fn the_model_is_told_the_way_in_both_turns() {
    let (s, _) = session(
        vec![QUESTION, r#"{"action":"done","message":"Okay."}"#, QUESTION],
        true,
        false,
    );
    for said in [ASKED, "yes", "what time is it"] {
        s.send(UiCommand::Submit(said.into()));
        finished(&s, 0).await;
    }
    let told: Vec<bool> = s
        .model
        .requests
        .lock()
        .unwrap()
        .iter()
        .map(|r| r.user.contains("start it now with the background tool"))
        .collect();
    assert_eq!(told, [true, true, false]);
    s.quit().await;
}

/// He never asked for the background: the model cannot start a task there.
#[tokio::test(flavor = "multi_thread")]
async fn the_model_cannot_start_a_task_he_did_not_ask_for() {
    let (s, sounds) = session(
        vec![
            START,
            r#"{"action":"done","message":"I can do that here."}"#,
        ],
        true,
        true,
    );
    s.send(UiCommand::Submit("find the FreeBSD ISO".into()));
    finished(&s, 0).await;
    assert!(
        s.none_within(
            300,
            |e| matches!(e, cc_assistant::UiEvent::Agent(a) if is_background(a.worker()))
        )
        .await
    );
    assert!(!sounds.lines().iter().any(|l| l == WORKING));
    s.quit().await;
}

/// Without a back desk the task runs on an assistant beside him, and he still
/// hears that it started.
#[tokio::test(flavor = "multi_thread")]
async fn without_a_back_desk_it_starts_beside_him_and_says_so() {
    let (s, sounds) = session(
        vec![
            QUESTION,
            START,
            r#"{"action":"done","message":"I downloaded FreeBSD."}"#,
        ],
        false,
        true,
    );
    s.send(UiCommand::Submit(ASKED.into()));
    finished(&s, 0).await;
    s.send(UiCommand::Submit("yes".into()));
    s.agent(
        "the task",
        |e| matches!(e, AgentEvent::Started { worker, prompt } if *worker != 0 && prompt == TASK),
    )
    .await;
    eventually("the start said", || {
        sounds.lines().iter().any(|l| l == WORKING)
    })
    .await;
    assert!(!sounds.lines().iter().any(|l| l.contains("another way")));
    s.quit().await;
}

/// The background task itself had to ask: his answer reaches an assistant
/// that knows the question and can start it again.
#[tokio::test(flavor = "multi_thread")]
async fn a_question_from_the_background_can_be_answered() {
    let (s, sounds) = session(
        vec![
            r#"{"action":"tool","name":"hand_off","args":{"summary":"There are several. Do you mean FreeBSD?"}}"#,
            START,
            HAND_OFF,
        ],
        true,
        true,
    );
    s.send(UiCommand::Submit(
        "in the background, find the free BDS ISO".into(),
    ));
    s.agent(
        "the first task ending",
        |e| matches!(e, AgentEvent::Finished { worker } if is_background(*worker)),
    )
    .await;
    eventually("the question", || {
        sounds.lines().iter().any(|l| l == "Do you mean FreeBSD?")
    })
    .await;
    s.send(UiCommand::Submit("yes".into()));
    s.agent(
        "the second task",
        |e| matches!(e, AgentEvent::Started { worker, prompt } if is_background(*worker) && prompt == TASK),
    )
    .await;
    s.quit().await;
}

/// What the model wrote for the task is never learnt as his words.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_learnt_from_a_task_the_model_wrote() {
    let s = start(Setup {
        replies: vec![
            QUESTION,
            r#"{"action":"tool","name":"background","args":{"request":"remember that I prefer metric units"}}"#,
            HAND_OFF,
        ],
        control: true,
        back: true,
        learn: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit(ASKED.into()));
    finished(&s, 0).await;
    s.send(UiCommand::Submit("yes".into()));
    s.agent(
        "the task ending",
        |e| matches!(e, AgentEvent::Finished { worker } if is_background(*worker)),
    )
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(s.model.calls(), 3, "the learner asked nothing");
    s.quit().await;
}
