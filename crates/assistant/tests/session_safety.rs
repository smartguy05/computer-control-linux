//! The safety rules the running session enforces: what Stop stops, when a
//! spoken or typed "yes" approves a background step, that an answer reaches
//! the confirmation it names, and that memory learns only from the user's own
//! words. Driven through `cc_assistant::session::run` with mocks.

mod common;

use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::session::Decision;
use cc_core::testing::DesktopCall;
use cc_core::workers::is_background;
use common::{CLICK, RISKY, Running, Setup, start};

const SENT: &str = r#"{"action":"done","message":"Sent."}"#;

fn clicked(calls: &[DesktopCall]) -> bool {
    calls.iter().any(|c| matches!(c, DesktopCall::Click(..)))
}

/// Start a background task and wait for its step to ask for approval; the
/// review's id.
async fn background_review(s: &Running) -> u64 {
    s.send(UiCommand::Submit(
        "in the background, send the message".into(),
    ));
    match s
        .until(
            "the background review",
            |e| matches!(e, UiEvent::Review { worker, .. } if is_background(*worker)),
        )
        .await
    {
        UiEvent::Review { id, .. } => id,
        _ => unreachable!(),
    }
}

/// Start a foreground input step and wait for its confirmation; its id.
async fn foreground_confirm(s: &Running) -> u64 {
    s.send(UiCommand::Submit("click the button".into()));
    match s
        .until("the foreground confirmation", |e| {
            matches!(e, UiEvent::Confirm { worker: 0, .. })
        })
        .await
    {
        UiEvent::Confirm { id, .. } => id,
        _ => unreachable!(),
    }
}

fn background_finished(e: &UiEvent) -> bool {
    matches!(e, UiEvent::Agent(AgentEvent::Finished { worker }) if is_background(*worker))
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_all_stops_the_foreground_but_a_background_review_keeps_waiting() {
    let s = start(Setup {
        replies: vec![RISKY, CLICK, SENT],
        control: true,
        back: true,
        ..Setup::default()
    });
    let review = background_review(&s).await;
    foreground_confirm(&s).await;

    s.send(UiCommand::StopAll);
    s.agent("the foreground turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    assert!(
        s.none_within(500, background_finished).await,
        "Stop leaves the background task waiting for its answer"
    );
    assert!(
        !clicked(&s.desktop.calls()),
        "the foreground step never ran"
    );

    // The background task was not stopped: approving its card still runs the step.
    s.send(UiCommand::Confirm {
        id: review,
        decision: Decision::Run,
    });
    s.agent(
        "the approved background step ran",
        |e| matches!(e, AgentEvent::Executed { worker, .. } if is_background(*worker)),
    )
    .await;
    assert!(clicked(&s.back.screen.calls()), "the background step ran");
    s.until("the background task ending", background_finished)
        .await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_stop_all_stop_background_answers_the_waiting_review() {
    let s = start(Setup {
        replies: vec![RISKY, CLICK],
        control: true,
        back: true,
        ..Setup::default()
    });
    background_review(&s).await;
    foreground_confirm(&s).await;
    s.send(UiCommand::StopAll);
    s.agent("the foreground turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    s.send(UiCommand::StopBackground);
    s.until("the background task ending", background_finished)
        .await;
    assert!(
        !clicked(&s.back.screen.calls()),
        "the background step never ran"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_background_answers_the_background_review_and_says_so() {
    let s = start(Setup {
        replies: vec![RISKY],
        control: true,
        back: true,
        ..Setup::default()
    });
    background_review(&s).await;
    s.send(UiCommand::StopBackground);
    s.until(
        "the notice",
        |e| matches!(e, UiEvent::Notice(n) if n == "Stopped the background task."),
    )
    .await;
    s.until("the background task ending", background_finished)
        .await;
    assert!(!clicked(&s.back.screen.calls()));
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn yes_approves_the_one_waiting_background_review() {
    let s = start(Setup {
        replies: vec![RISKY, SENT],
        control: true,
        back: true,
        ..Setup::default()
    });
    background_review(&s).await;
    s.send(UiCommand::Submit("yes".into()));
    let mut foreground_started = false;
    loop {
        let e = s.until("the background task's events", |_| true).await;
        if matches!(e, UiEvent::Agent(AgentEvent::Started { worker: 0, .. })) {
            foreground_started = true;
        }
        if background_finished(&e) {
            break;
        }
    }
    assert!(clicked(&s.back.screen.calls()), "the approved step ran");
    assert!(!foreground_started, "the yes was an answer, not a request");
    assert_eq!(s.model.calls(), 2, "no model call for the yes");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_skips_the_one_waiting_background_review() {
    let s = start(Setup {
        replies: vec![RISKY, SENT],
        control: true,
        back: true,
        ..Setup::default()
    });
    background_review(&s).await;
    s.send(UiCommand::Submit("no".into()));
    s.agent(
        "the step skipped",
        |e| matches!(e, AgentEvent::Skipped { worker, .. } if is_background(*worker)),
    )
    .await;
    assert!(!clicked(&s.back.screen.calls()));
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn yes_with_no_background_review_waiting_is_an_ordinary_request() {
    let s = start(Setup {
        replies: vec![r#"{"action":"done","message":"Yes to what?"}"#],
        control: true,
        back: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("yes".into()));
    s.agent(
        "a foreground turn for the yes",
        |e| matches!(e, AgentEvent::Started { worker: 0, prompt } if prompt == "yes"),
    )
    .await;
    s.agent(
        "its reply",
        |e| matches!(e, AgentEvent::Reply { worker: 0, text } if text == "Yes to what?"),
    )
    .await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_reaches_the_confirmation_it_names() {
    let s = start(Setup {
        replies: vec![CLICK, r#"{"action":"done","message":"Clicked."}"#],
        control: true,
        ..Setup::default()
    });
    let id = foreground_confirm(&s).await;
    s.send(UiCommand::Confirm {
        id: id + 1000,
        decision: Decision::Run,
    });
    assert!(
        s.none_within(300, |e| matches!(
            e,
            UiEvent::Agent(AgentEvent::Executed { .. })
        ))
        .await,
        "an answer to another id runs nothing"
    );
    s.send(UiCommand::Confirm {
        id,
        decision: Decision::Run,
    });
    s.agent("the step ran", |e| {
        matches!(e, AgentEvent::Executed { worker: 0, .. })
    })
    .await;
    assert!(clicked(&s.desktop.calls()));
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_approval_card_button_answers_its_review() {
    let s = start(Setup {
        replies: vec![RISKY, SENT],
        control: true,
        back: true,
        ..Setup::default()
    });
    let id = background_review(&s).await;
    s.send(UiCommand::Card {
        id,
        button: "approve".into(),
    });
    s.agent(
        "the approved step ran",
        |e| matches!(e, AgentEvent::Executed { worker, .. } if is_background(*worker)),
    )
    .await;
    assert!(clicked(&s.back.screen.calls()));
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_learns_from_the_users_words_after_the_turn_not_from_tool_output() {
    let s = start(Setup {
        replies: vec![
            r#"{"action":"tool","name":"calculator","args":{"expression":"6*7+1000"}}"#,
            r#"{"action":"done","message":"That is 1042."}"#,
            r#"{"save":[{"kind":"preference","text":"Prefers metric units","say":"you prefer metric units"}],"forget":[]}"#,
        ],
        learn: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "remember that I prefer metric units, and what is six times seven plus a thousand".into(),
    ));
    s.agent("the end of the turn", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    let memory = s.memory.clone().expect("memory is on");
    tokio::time::timeout(common::PATIENCE, async {
        while memory.entries().is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("something was learned after the turn");
    let entries = memory.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].text, "Prefers metric units");

    let requests = s.model.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 3, "two steps, then one learning call");
    let learning = &requests[2];
    assert!(
        learning
            .user
            .contains("remember that I prefer metric units"),
        "{}",
        learning.user
    );
    assert!(
        !learning.user.contains("1042"),
        "the tool's output never reaches the learner: {}",
        learning.user
    );
    assert!(learning.image.is_none(), "nor does the screen");
    s.quit().await;
}
