//! Spoken approvals and Stop in the running session: the Stop key ends an open
//! spoken question at once, a "Juniper, stop" that cuts a question off stops
//! the turn, and in a live voice session (where approvals wait on the card) no
//! review card counts down. The voice is a `ScriptedHearing` (`Parts::hearing`).

mod common;

use cc_assistant::approve::ScriptedHearing;
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ApproveBy, ConfirmPolicy, VoiceMode};
use cc_core::session::question::WONT_DO;
use cc_core::testing::DesktopCall;
use common::approve::eventually;
use common::{CLICK, RISKY, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const DONE: &str = r#"{"action":"done","message":"Done."}"#;

fn clicked(calls: &[DesktopCall]) -> bool {
    calls.iter().any(|c| matches!(c, DesktopCall::Click(..)))
}

fn finished(e: &AgentEvent) -> bool {
    matches!(e, AgentEvent::Finished { worker: 0 })
}

#[tokio::test(flavor = "multi_thread")]
async fn under_voice_the_stop_key_ends_the_question_and_gives_the_microphone_back() {
    let hearing = Arc::new(ScriptedHearing::held([]));
    let s = start(Setup {
        replies: vec![CLICK, CLICK, DONE],
        control: true,
        approve_by: ApproveBy::Voice,
        hearing: Some(hearing.clone()),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the buttons".into()));
    eventually("the question listening", || hearing.listening() == 1).await;
    s.send(UiCommand::StopAll);
    s.agent("the turn ending", finished).await;
    eventually("listening withdrawn", || hearing.listening() == 0).await;
    assert!(!clicked(&s.desktop.calls()), "nothing ran");
    assert_eq!(hearing.said().len(), 1, "no WONT_DO, no asking again");
    assert!(
        !hearing.said().iter().any(|l| l == WONT_DO),
        "{:?}",
        hearing.said()
    );
    // The next request is a request again, not held back for an answer.
    s.send(UiCommand::Submit("open my email".into()));
    s.agent(
        "the next request",
        |e| matches!(e, AgentEvent::Started { prompt, .. } if prompt.contains("open my email")),
    )
    .await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_said_over_the_question_stops_the_turn() {
    // "Juniper, stop" while the question plays: the wake word cuts it off and
    // the hands-free loop submits "stop" while the question is still asked.
    let hearing = Arc::new(
        ScriptedHearing::held([])
            .cut_off(1)
            .speaking_for(Duration::from_secs(3)),
    );
    let s = start(Setup {
        replies: vec![CLICK, CLICK, DONE],
        control: true,
        approve_by: ApproveBy::Voice,
        hearing: Some(hearing.clone()),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the buttons".into()));
    // The question was cut off and is being said again (not listening yet).
    eventually("the question asked again", || hearing.says() == 2).await;
    assert_eq!(hearing.listens(), 0);
    s.send(UiCommand::Submit("stop".into()));
    s.until(
        "the Stop key's notice",
        |e| matches!(e, UiEvent::Notice(n) if n == "Stopped."),
    )
    .await;
    s.agent("the turn ending", finished).await;
    assert_eq!(hearing.listens(), 0, "the stopped question never listened");
    assert!(!clicked(&s.desktop.calls()), "no step ran");
    assert_eq!(s.model.calls(), 1, "no later step was planned");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn in_a_live_session_no_review_card_counts_down() {
    for by in [ApproveBy::Voice, ApproveBy::Both] {
        let s = start(Setup {
            replies: vec![RISKY, DONE],
            control: true,
            approve_by: by,
            voice: Some(VoiceMode::Live),
            confirm: Some(ConfirmPolicy::Risky),
            ..Setup::default()
        });
        s.send(UiCommand::Submit("send the message".into()));
        let (id, seconds) = match s
            .until("the review card", |e| {
                matches!(e, UiEvent::Review { worker: 0, .. })
            })
            .await
        {
            UiEvent::Review { id, seconds, .. } => (id, seconds),
            _ => unreachable!(),
        };
        assert_eq!(seconds, 0, "risky steps never run on their own ({by:?})");
        s.send(UiCommand::Confirm {
            id,
            decision: cc_core::session::Decision::Skip,
        });
        s.agent("the turn ending", finished).await;
        assert!(!clicked(&s.desktop.calls()));
        s.quit().await;
    }
}
