//! Spoken approvals in the running session (`cc_assistant::session::run`):
//! `approve_by` picks the confirmer, a spoken "stop" stops the turn the Stop
//! key's way, a spoken answer takes the card down, nothing said while a
//! question is open becomes a request, and a high-risk background step needs
//! its own verb. The voice is a `ScriptedHearing` (`Parts::hearing`).

mod common;

use cc_assistant::approve::{Heard, ScriptedHearing};
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ApproveBy, Config};
use cc_core::session::{Decision, question};
use cc_core::testing::DesktopCall;
use cc_core::workers::is_background;
use common::approve::{action, eventually};
use common::{CLICK, Running, Setup, start};
use std::sync::Arc;

const DONE: &str = r#"{"action":"done","message":"Done."}"#;

fn clicked(calls: &[DesktopCall]) -> bool {
    calls.iter().any(|c| matches!(c, DesktopCall::Click(..)))
}

fn session(by: ApproveBy, hearing: &Arc<ScriptedHearing>, replies: Vec<&'static str>) -> Running {
    start(Setup {
        replies,
        control: true,
        approve_by: by,
        hearing: Some(hearing.clone()),
        ..Setup::default()
    })
}

fn finished(e: &AgentEvent) -> bool {
    matches!(e, AgentEvent::Finished { worker: 0 })
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_card_never_uses_the_voice_and_behaves_as_before() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let s = session(ApproveBy::Card, &hearing, vec![CLICK, DONE]);
    s.send(UiCommand::Submit("click the button".into()));
    let id = match s
        .until("the confirm card", |e| {
            matches!(e, UiEvent::Confirm { worker: 0, .. })
        })
        .await
    {
        UiEvent::Confirm { id, .. } => id,
        _ => unreachable!(),
    };
    assert!(
        s.none_within(300, |e| matches!(
            e,
            UiEvent::Agent(AgentEvent::Executed { .. })
        ))
        .await,
        "the card waits for its button"
    );
    s.send(UiCommand::Confirm {
        id,
        decision: Decision::Run,
    });
    s.agent("the step ran", |e| {
        matches!(e, AgentEvent::Executed { worker: 0, .. })
    })
    .await;
    assert!(
        hearing.said().is_empty(),
        "nothing is asked aloud under card"
    );
    assert_eq!(hearing.listens(), 0);
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn under_voice_a_spoken_yes_runs_the_step_with_no_card() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let s = session(ApproveBy::Voice, &hearing, vec![CLICK, DONE]);
    s.send(UiCommand::Submit("click the button".into()));
    loop {
        let e = s.until("the turn's events", |_| true).await;
        assert!(
            !matches!(e, UiEvent::Confirm { .. } | UiEvent::Review { .. }),
            "no card under voice: {e:?}"
        );
        if matches!(&e, UiEvent::Agent(a) if finished(a)) {
            break;
        }
    }
    assert!(clicked(&s.desktop.calls()));
    assert_eq!(hearing.listens(), 1);
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spoken_stop_stops_the_turn_like_the_stop_key() {
    let hearing = Arc::new(ScriptedHearing::answers(["stop"]));
    let s = session(ApproveBy::Voice, &hearing, vec![CLICK, CLICK, DONE]);
    s.send(UiCommand::Submit("click the buttons".into()));
    // Both, in either order: the turn ends as the Stop key's command runs.
    let (mut notice, mut ended) = (false, false);
    while !(notice && ended) {
        match s
            .until("the Stop key's notice and the turn ending", |e| {
                matches!(e, UiEvent::Notice(n) if n == "Stopped.")
                    || matches!(e, UiEvent::Agent(a) if finished(a))
            })
            .await
        {
            UiEvent::Notice(_) => notice = true,
            _ => ended = true,
        }
    }
    assert!(!clicked(&s.desktop.calls()), "no step ran");
    assert_eq!(s.model.calls(), 1, "no later step was planned");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn under_both_a_spoken_answer_takes_the_card_down() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let s = session(ApproveBy::Both, &hearing, vec![CLICK, DONE]);
    s.send(UiCommand::Submit("click the button".into()));
    let id = match s
        .until("the confirm card", |e| {
            matches!(e, UiEvent::Confirm { worker: 0, .. })
        })
        .await
    {
        UiEvent::Confirm { id, .. } => id,
        _ => unreachable!(),
    };
    s.until(
        "the card taken down",
        |e| matches!(e, UiEvent::DismissCard(i) if *i == id),
    )
    .await;
    s.agent("the step ran", |e| {
        matches!(e, AgentEvent::Executed { worker: 0, .. })
    })
    .await;
    s.quit().await;
}

/// Wait for the interceptor's notice that it held a request back.
async fn held_back(s: &Running) {
    s.until(
        "the request held back",
        |e| matches!(e, UiEvent::Notice(n) if n.contains("waiting for your answer")),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn speech_while_a_question_is_open_is_not_a_request() {
    for by in [ApproveBy::Voice, ApproveBy::Both] {
        let hearing = Arc::new(ScriptedHearing::held([]));
        let s = session(by, &hearing, vec![CLICK, DONE, DONE]);
        s.send(UiCommand::Submit("click the button".into()));
        eventually("the question listening", || hearing.listening() == 1).await;
        // What the hands-free loop or the panel would submit while the question is open.
        s.send(UiCommand::Submit("yes please".into()));
        held_back(&s).await;
        hearing.release(Heard::Said("no".into()));
        s.agent("the step skipped", |e| {
            matches!(e, AgentEvent::Skipped { worker: 0, .. })
        })
        .await;
        s.agent("the turn ending", finished).await;
        assert!(
            s.none_within(500, |e| matches!(
                e,
                UiEvent::Agent(AgentEvent::Started { prompt, .. }) if prompt.contains("yes please")
            ))
            .await,
            "the answer-like speech never became a request ({by:?})"
        );
        assert_eq!(s.model.calls(), 2, "only the approved turn's two steps");
        assert!(!clicked(&s.desktop.calls()));
        let window = std::time::Duration::from_millis(Config::default().control.approve_window_ms);
        assert_eq!(hearing.windows(), [window], "control.approve_window_ms");
        s.quit().await;
    }
}

/// A background step that pays money and waits for approval.
const PAY: &str =
    r#"{"action":"click","x":0.5,"y":0.5,"message":"Pay £20 to Tesco","review":true}"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_high_risk_background_step_needs_its_verb_by_voice_too() {
    let s = start(Setup {
        replies: vec![PAY, DONE],
        control: true,
        back: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("in the background, pay Tesco".into()));
    s.until(
        "the background review",
        |e| matches!(e, UiEvent::Review { worker, .. } if is_background(*worker)),
    )
    .await;
    s.send(UiCommand::Submit("yes".into()));
    assert!(
        s.none_within(500, |e| matches!(
            e,
            UiEvent::Agent(AgentEvent::Executed { .. } | AgentEvent::Started { worker: 0, .. })
        ))
        .await,
        "a bare yes neither pays nor becomes a request"
    );
    assert!(!clicked(&s.back.screen.calls()));
    let verb = question::step_verb(&action(PAY), None);
    s.send(UiCommand::Submit(format!("yes, {verb} it")));
    s.agent(
        "the background step ran",
        |e| matches!(e, AgentEvent::Executed { worker, .. } if is_background(*worker)),
    )
    .await;
    assert!(clicked(&s.back.screen.calls()));
    s.quit().await;
}
