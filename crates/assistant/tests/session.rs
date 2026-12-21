//! `cc_assistant::session::run`: the assistant every OS binary runs, driven
//! through its channels with no platform (mocks, voice off, no speaker).
//! Turns, quitting, IPC and shortcut requests, and the hidden-apps menu.

mod common;

use cc_assistant::session::Request;
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use common::{Setup, start};
use std::sync::atomic::Ordering;

const HELLO: &str = r#"{"action":"done","message":"Hello there."}"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_submitted_request_runs_a_turn_and_the_ui_gets_its_reply() {
    let s = start(Setup {
        replies: vec![HELLO],
        ..Setup::default()
    });
    s.send(UiCommand::Submit("say hello".into()));
    s.until(
        "the user's words",
        |e| matches!(e, UiEvent::UserSaid(t) if t == "say hello"),
    )
    .await;
    s.agent(
        "the turn's start",
        |e| matches!(e, AgentEvent::Started { worker: 0, prompt } if prompt == "say hello"),
    )
    .await;
    s.agent(
        "the reply",
        |e| matches!(e, AgentEvent::Reply { worker: 0, text } if text == "Hello there."),
    )
    .await;
    s.agent("the end of the turn", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    assert_eq!(s.model.calls(), 1);
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn quit_ends_the_session_and_stops_the_back_desk() {
    let s = start(Setup {
        control: true,
        back: true,
        ..Setup::default()
    });
    // The back desk a crashed run left behind is cleaned up at startup.
    let life = s.life.clone();
    tokio::time::timeout(common::PATIENCE, async {
        while life.reaped.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("leftovers reaped at startup");
    assert_eq!(life.stopped.load(Ordering::SeqCst), 0);
    s.quit().await;
    assert_eq!(
        life.stopped.load(Ordering::SeqCst),
        1,
        "Quit stops the back desk"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ipc_requests_reach_the_session() {
    let s = start(Setup {
        replies: vec![HELLO],
        ..Setup::default()
    });
    s.request(Request::Toggle);
    s.until("the panel toggled", |e| matches!(e, UiEvent::Toggle))
        .await;
    s.request(Request::Command(UiCommand::ShowPanel));
    s.until("the panel shown", |e| matches!(e, UiEvent::Show))
        .await;
    // `<app> ask …`
    s.request(Request::Command(UiCommand::Submit("say hello".into())));
    s.agent("the reply", |e| {
        matches!(e, AgentEvent::Reply { worker: 0, .. })
    })
    .await;
    s.request(Request::Command(UiCommand::StopAll));
    s.until(
        "the stop notice",
        |e| matches!(e, UiEvent::Notice(n) if n == "Stopped."),
    )
    .await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_talk_key_without_voice_toggles_the_panel_when_there_is_no_overlay() {
    let s = start(Setup::default());
    s.request(Request::TalkKey);
    s.until("the panel toggled", |e| matches!(e, UiEvent::Toggle))
        .await;
    assert!(s.overlay.calls().is_empty());
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_talk_key_without_voice_opens_the_overlays_text_box() {
    let s = start(Setup {
        overlay: true,
        ..Setup::default()
    });
    s.request(Request::TalkKey);
    let overlay = s.overlay.clone();
    tokio::time::timeout(common::PATIENCE, async {
        while !overlay.calls().iter().any(|c| c == "show_entry") {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the overlay's text box opened");
    assert!(
        s.none_within(300, |e| matches!(e, UiEvent::Toggle | UiEvent::Show))
            .await,
        "with an overlay the panel stays as it is"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overlay_that_stops_answering_the_talk_key_does_not_hold_up_stop() {
    let s = start(Setup {
        overlay: true,
        overlay_hangs: true,
        ..Setup::default()
    });
    s.request(Request::TalkKey);
    let overlay = s.overlay.clone();
    tokio::time::timeout(common::PATIENCE, async {
        while !overlay.calls().iter().any(|c| c == "show_entry") {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the overlay was asked for its text box");
    s.send(UiCommand::StopAll);
    s.until(
        "the stop notice while the overlay hangs",
        |e| matches!(e, UiEvent::Notice(n) if n == "Stopped."),
    )
    .await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn peeking_without_background_tasks_says_why() {
    let s = start(Setup::default());
    s.send(UiCommand::PeekBackground);
    s.until(
        "the notice",
        |e| matches!(e, UiEvent::Notice(n) if n.starts_with("Background tasks are off")),
    )
    .await;
    s.quit().await;
}

fn privacy(app: &str, action: &str, seconds: u32) -> UiCommand {
    UiCommand::Privacy {
        app: app.into(),
        action: action.into(),
        seconds,
    }
}

fn names(snapshot: &UiEvent, app: &str) -> bool {
    matches!(snapshot, UiEvent::Privacy(json) if json.to_lowercase().contains(app))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hidden_apps_menu_changes_the_shared_policy_and_sends_its_snapshot() {
    let s = start(Setup::default());
    s.send(privacy("Firefox", "mark", 0));
    s.until("a snapshot naming the app", |e| names(e, "firefox"))
        .await;
    assert!(s.privacy.is_sensitive("Firefox"), "marked");

    s.send(privacy("Firefox", "allow", 60));
    let shown = s
        .until("a snapshot with the app allowed", |e| {
            names(e, "firefox")
                && matches!(e, UiEvent::Privacy(j) if j.contains("\"allowed\":true"))
        })
        .await;
    assert!(matches!(shown, UiEvent::Privacy(_)));

    s.send(privacy("Firefox", "hide", 0));
    s.until("a snapshot with the app hidden again", |e| {
        names(e, "firefox") && matches!(e, UiEvent::Privacy(j) if j.contains("\"allowed\":false"))
    })
    .await;

    s.send(privacy("Firefox", "unmark", 0));
    s.until(
        "a snapshot without the app",
        |e| matches!(e, UiEvent::Privacy(j) if !j.to_lowercase().contains("firefox")),
    )
    .await;
    assert!(!s.privacy.is_sensitive("Firefox"), "unmarked");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hidden_apps_menu_sends_its_snapshot_at_once() {
    // Mark then unmark at once: the policy ends as it began, so the once-a-second
    // watcher has nothing to send, and only the command loop's own snapshot can
    // name the app.
    let s = start(Setup::default());
    s.send(privacy("Firefox", "mark", 0));
    s.send(privacy("Firefox", "unmark", 0));
    s.until("a snapshot naming the app", |e| names(e, "firefox"))
        .await;
    // That one was sent after "mark"; the one after "unmark" follows.
    s.until("a snapshot without the app", |e| {
        matches!(e, UiEvent::Privacy(_)) && !names(e, "firefox")
    })
    .await;
    assert!(!s.privacy.is_sensitive("Firefox"));
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_the_model_says_changes_the_hidden_apps() {
    let s = start(Setup {
        replies: vec![
            r#"{"action":"done","message":"mark Firefox. unmark Firefox. allow Firefox."}"#,
        ],
        ..Setup::default()
    });
    s.privacy.mark("Firefox").unwrap();
    s.send(UiCommand::Submit("hide or show my apps".into()));
    s.agent("the end of the turn", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    assert!(s.privacy.is_sensitive("Firefox"));
    let snapshot = s.privacy.snapshot(std::time::Instant::now());
    assert!(snapshot.iter().all(|a| !a.allowed), "{snapshot:?}");
    s.quit().await;
}

const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"Found it.","title":"Found X","url":"https://example.com/x"}}"#;

/// Run one background task to its hand-off card, with or without overlay cards;
/// the titles the notifier was asked to show.
async fn hand_off_notes(cards: bool) -> Vec<String> {
    let s = start(Setup {
        replies: vec![HAND_OFF],
        control: true,
        back: true,
        cards,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("in the background, find X".into()));
    s.until("the hand-off card", |e| {
        matches!(e, UiEvent::HandOff { .. })
    })
    .await;
    // The notification is sent from a task of its own.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let titles = s.notes.titles();
    s.quit().await;
    titles
}

#[tokio::test(flavor = "multi_thread")]
async fn hand_offs_become_notifications_only_when_the_overlay_has_no_cards() {
    // `contains`, not equality: with an instant mock model the hand-off can
    // arrive before the fan-out has seen the task start, and the task's reply
    // is then handed off a second time (see .memories/features/background).
    let notes = hand_off_notes(false).await;
    assert!(notes.contains(&"Done: Found X".to_string()), "{notes:?}");
    assert!(
        hand_off_notes(true).await.is_empty(),
        "with overlay cards the card is enough"
    );
}
