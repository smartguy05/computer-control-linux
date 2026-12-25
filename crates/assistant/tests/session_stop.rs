//! One Stop, wherever it comes from, ends the foreground and says so to the UI
//! (`UiEvent::Stopped`): the turn, its cards and its words. Said ("stop") it is
//! the same as pressed. And an overlay that comes while the session runs is
//! used from then on.

mod common;

use cc_assistant::session::Request;
use cc_assistant::{OverlayCaps, OverlayLink, StopSource, UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::session::Decision;
use cc_core::testing::DesktopCall;
use common::approve::eventually;
use common::pill::FakePill;
use common::{CLICK, Running, Setup, start};
use std::sync::Arc;

const DONE: &str = r#"{"action":"done","message":"All done."}"#;

fn session(replies: Vec<&'static str>) -> Running {
    start(Setup {
        replies,
        control: true,
        ..Setup::default()
    })
}

/// A turn that waits at its card.
async fn asked(s: &Running) -> u64 {
    s.send(UiCommand::Submit("click the button".into()));
    match s
        .until("the card", |e| matches!(e, UiEvent::Confirm { .. }))
        .await
    {
        UiEvent::Confirm { id, .. } => id,
        _ => unreachable!(),
    }
}

/// The UI is told of the Stop once, then its notice; the turn ends with no step.
async fn all_stopped(s: &Running) {
    let (mut told, mut noticed, mut ended) = (0, false, false);
    while !(noticed && ended) {
        match s.until("the notice and the turn's end", |_| true).await {
            UiEvent::Stopped(_) => told += 1,
            UiEvent::Notice(n) if n == "Stopped." => {
                assert_eq!(told, 1, "the pill rests before the notice");
                noticed = true;
            }
            UiEvent::Agent(AgentEvent::Finished { worker: 0 }) => ended = true,
            _ => {}
        }
    }
    assert_eq!(told, 1);
    let clicked = |c: &DesktopCall| matches!(c, DesktopCall::Click(..));
    assert!(!s.desktop.calls().iter().any(clicked));
}

#[tokio::test(flavor = "multi_thread")]
async fn every_stop_ends_the_turn_and_its_card() {
    for from in [
        UiCommand::StopAll,
        UiCommand::StopFrom(StopSource::Shortcut),
        UiCommand::StopFrom(StopSource::Button),
        // Said, or typed.
        UiCommand::Submit("stop".into()),
        UiCommand::Submit("Stop!".into()),
    ] {
        let s = session(vec![CLICK, DONE]);
        let id = asked(&s).await;
        s.request(Request::Command(from));
        all_stopped(&s).await;
        // An answer that comes too late (the countdown's end) runs nothing.
        s.send(UiCommand::Confirm {
            id,
            decision: Decision::Run,
        });
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert_eq!(s.model.calls(), 1);
        all_quiet(&s).await;
        s.quit().await;
    }
}

async fn all_quiet(s: &Running) {
    let started = |e: &UiEvent| matches!(e, UiEvent::Agent(AgentEvent::Started { .. }));
    assert!(s.none_within(200, started).await);
}

/// A second Stop tells the UI again, so whatever is stale goes.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_with_nothing_running_is_told_too() {
    let s = session(vec![DONE]);
    for _ in 0..2 {
        s.send(UiCommand::StopFrom(StopSource::Tray));
        s.until("the stop", |e| matches!(e, UiEvent::Stopped(_)))
            .await;
    }
    // Said alone it is no request for the model either.
    for said in ["stop", "Stop it.", "please stop"] {
        s.send(UiCommand::Submit(said.into()));
        s.until("the stop", |e| matches!(e, UiEvent::Stopped(_)))
            .await;
    }
    assert_eq!(s.model.calls(), 0);
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_to_stop_something_else_is_a_request() {
    let s = session(vec![DONE]);
    s.send(UiCommand::Submit("stop the music".into()));
    s.agent("the answer", |e| matches!(e, AgentEvent::Reply { .. }))
        .await;
    s.quit().await;
}

/// However a card is answered the UI hears that it is gone, so an overlay that
/// comes back never shows it again.
#[tokio::test(flavor = "multi_thread")]
async fn an_answered_card_is_gone() {
    let s = session(vec![CLICK, DONE]);
    let id = asked(&s).await;
    s.send(UiCommand::Confirm {
        id,
        decision: Decision::Skip,
    });
    s.until(
        "the card gone",
        |e| matches!(e, UiEvent::DismissCard(i) if *i == id),
    )
    .await;
    s.quit().await;
}

/// A hand-off's card too.
#[tokio::test(flavor = "multi_thread")]
async fn an_answered_hand_off_is_gone() {
    let s = start(Setup {
        replies: vec![HAND_OFF],
        control: true,
        back: true,
        cards: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("in the background, find X".into()));
    let UiEvent::HandOff { id, .. } = s
        .until("the card", |e| matches!(e, UiEvent::HandOff { .. }))
        .await
    else {
        unreachable!()
    };
    let button = "dismiss".to_string();
    s.send(UiCommand::Card { id, button });
    s.until(
        "the card gone",
        |e| matches!(e, UiEvent::DismissCard(i) if *i == id),
    )
    .await;
    s.quit().await;
}

const CARDS: OverlayCaps = OverlayCaps {
    cards: true,
    marks: true,
    privacy: true,
};

#[tokio::test(flavor = "multi_thread")]
async fn the_talk_key_uses_an_overlay_that_came_later() {
    let link = OverlayLink::default();
    let s = start(Setup {
        link: Some(link.clone()),
        ..Setup::default()
    });
    s.request(Request::TalkKey);
    s.until("the panel, with no overlay", |e| {
        matches!(e, UiEvent::Toggle)
    })
    .await;
    let pill = Arc::new(FakePill::default());
    link.connect(pill.clone(), CARDS);
    s.request(Request::TalkKey);
    eventually("its text box", || pill.shown().line == "entry").await;
    s.quit().await;
}

const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"Found it.","title":"Found X","url":"https://example.com/x"}}"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_hand_off_is_no_notification_once_an_overlay_came() {
    let link = OverlayLink::default();
    let s = start(Setup {
        replies: vec![HAND_OFF, HAND_OFF],
        control: true,
        back: true,
        link: Some(link.clone()),
        ..Setup::default()
    });
    let find = || s.send(UiCommand::Submit("in the background, find X".into()));
    find();
    eventually("a notification", || !s.notes.titles().is_empty()).await;
    s.until("the task's end", |e| matches!(e, UiEvent::Background(0)))
        .await;
    let before = s.notes.titles().len();
    link.connect(Arc::new(FakePill::default()), CARDS);
    find();
    s.until("the card", |e| matches!(e, UiEvent::HandOff { .. }))
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(s.notes.titles().len(), before, "its card is enough");
    s.quit().await;
}
