//! The running session while the screen cannot be seen (C8): a question that
//! needs no screen is answered; one that needs it ends with what the user must
//! do ("Unlock it and ask me again."), not "I couldn't finish that"; and such
//! turns are no trouble: two of them never lead to a problem-report offer.
//! Heard through `RecordingSounds` and a `ScriptedHearing`; nothing plays.

mod common;

use cc_assistant::UiCommand;
use cc_assistant::approve::ScriptedHearing;
use cc_assistant::voice::RecordingSounds;
use cc_core::config::{ConfirmPolicy, VoiceMode};
use cc_core::testing::MockTracker;
use cc_core::{AgentEvent, ScreenBlock};
use common::approve::eventually;
use common::{CLICK, Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const LOCKED_LINE: &str =
    "The computer is locked, so I can't see the screen. Unlock it and ask me again.";
const LOCKED_NOTE: &str = "The screen cannot be seen right now: the computer is locked.";
const TIME: &str = r#"{"action":"done","message":"It's five past two."}"#;

fn locked(replies: Vec<&'static str>, sounds: &Arc<RecordingSounds>) -> Running {
    start(Setup {
        replies,
        control: true,
        confirm: Some(ConfirmPolicy::Never),
        blocked: Some(ScreenBlock::Locked),
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..Setup::default()
    })
}

async fn turn(s: &Running, text: &str) {
    s.send(UiCommand::Submit(text.into()));
    s.agent("the turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_that_needs_no_screen_is_answered_while_locked() {
    let sounds = Arc::new(RecordingSounds::default());
    let s = locked(vec![TIME], &sounds);
    turn(&s, "what time is it").await;
    eventually("the answer spoken", || {
        sounds.lines().iter().any(|l| l == "It's five past two.")
    })
    .await;
    let request = s.model.requests.lock().unwrap()[0].clone();
    assert!(request.image.is_none());
    assert!(request.user.contains(LOCKED_NOTE), "{}", request.user);
    assert!(
        !sounds.lines().iter().any(|l| l.starts_with("I couldn't")),
        "{:?}",
        sounds.lines()
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_needs_the_screen_says_to_unlock() {
    let sounds = Arc::new(RecordingSounds::default());
    let s = locked(vec![CLICK; 6], &sounds);
    turn(&s, "open my email").await;
    eventually("the lock's line", || {
        sounds.lines().iter().any(|l| l == LOCKED_LINE)
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let lines = sounds.lines();
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("I couldn't finish") || l.contains("stronger model")),
        "{lines:?}"
    );
    assert!(
        s.desktop.calls().is_empty(),
        "nothing sent: {:?}",
        s.desktop.calls()
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_step_is_not_announced_as_if_it_ran() {
    const OPENING: &str =
        r#"{"action":"click","x":0.5,"y":0.5,"say":"Opening your email.","message":"Open mail"}"#;
    let sounds = Arc::new(RecordingSounds::default());
    let s = locked(vec![OPENING; 6], &sounds);
    turn(&s, "open my email").await;
    eventually("the lock's line", || {
        sounds.lines().iter().any(|l| l == LOCKED_LINE)
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let lines = sounds.lines();
    assert!(
        !lines.iter().any(|l| l == "Opening your email."),
        "{lines:?}"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn locked_turns_never_offer_a_problem_report() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        replies: vec![CLICK; 8],
        control: true,
        confirm: Some(ConfirmPolicy::Never),
        blocked: Some(ScreenBlock::Locked),
        report: true,
        hearing: Some(hearing.clone()),
        tracker: Some(tracker.clone()),
        ..Setup::default()
    });
    turn(&s, "open my email").await;
    turn(&s, "read me the news").await;
    turn(&s, "open my email").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(hearing.says(), 0, "no offer: {:?}", hearing.said());
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    s.quit().await;
}
