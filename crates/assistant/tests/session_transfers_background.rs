//! The same for a task on the back desk (its own browser saves into his
//! Downloads folder), and what a Stop does to a wait anywhere.

mod common;

use cc_assistant::{UiCommand, UiEvent};
use cc_core::testing::BackCall;
use cc_core::workers::is_background;
use common::Setup;
use common::approve::eventually;
use common::transfers::*;
use std::time::Duration;

const BEHIND: &str = "in the background, download the free BSD ISO";
const WORKING: &str = "Okay, I'm working on that in the background.";
const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"The FreeBSD 15.2 ISO is downloading.","title":"FreeBSD","url":"https://www.freebsd.org/where/"}}"#;

fn behind(cards: bool) -> Bed {
    bed(Setup {
        replies: vec![ISO, HAND_OFF],
        back: true,
        cards,
        ..Setup::default()
    })
}

/// The task's end, its card with the file and the notification come at the
/// real end; nothing before, and its browser stays open until then.
#[tokio::test(flavor = "multi_thread")]
async fn a_background_download_is_told_once_when_it_is_done() {
    for cards in [true, false] {
        let b = behind(cards);
        b.ask(BEHIND);
        b.begins(NAME).await;
        b.turn_ends(is_background).await;
        b.says(&[WORKING]).await;
        b.stays_quiet("while it downloads").await;
        let let_go = |c: &BackCall| matches!(c, BackCall::FinishTask | BackCall::ReleaseTask);
        assert!(
            !b.s.back.calls().iter().any(let_go),
            "its browser is closed"
        );
        b.finishes(NAME);
        let card = |e: &UiEvent| matches!(e, UiEvent::HandOff { .. });
        let UiEvent::HandOff { buttons, .. } = b.s.until("the card", card).await else {
            unreachable!()
        };
        assert_eq!(buttons[0], "show=Show the file", "{buttons:?}");
        b.says(&[WORKING, READY]).await;
        // Without cards this is the only one: not the card's as well.
        b.notifies(&["Download ready"]).await;
        let back = b.s.back.clone();
        eventually("the back desk let go", || back.calls().iter().any(let_go)).await;
        b.rests().await;
        b.stays_quiet("afterwards").await;
        b.s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_download_that_stopped_is_told_once() {
    let b = behind(true);
    b.ask(BEHIND);
    b.begins(NAME).await;
    b.turn_ends(is_background).await;
    b.gives_up(NAME);
    // Its card says so too, in place of the task's own words.
    let card = |e: &UiEvent| {
        matches!(e, UiEvent::HandOff { title, summary, .. }
            if title == "Download stopped" && summary == STOPPED)
    };
    b.s.until("the card", card).await;
    b.says(&[WORKING, STOPPED]).await;
    b.notifies(&["Download stopped"]).await;
    b.rests().await;
    b.stays_quiet("afterwards").await;
    b.s.quit().await;
}

/// The model says it is there while it is not: the files know better.
#[tokio::test(flavor = "multi_thread")]
async fn the_files_decide_not_the_models_word() {
    const CLAIMS: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"I downloaded the FreeBSD ISO.","title":"FreeBSD"}}"#;
    let b = bed(Setup {
        replies: vec![ISO, CLAIMS],
        back: true,
        cards: true,
        ..Setup::default()
    });
    b.ask(BEHIND);
    b.begins(NAME).await;
    b.turn_ends(is_background).await;
    b.stays_quiet("while it downloads").await;
    b.finishes(NAME);
    b.says(&[WORKING, READY]).await;
    b.s.quit().await;
}

/// Stop ends the wait and nothing more is said about it, wherever the
/// download runs; the download itself is the browser's.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_ends_the_wait() {
    let voice = || UiCommand::Submit("stop the background task".into());
    for (case, back, stop) in [
        ("Stop, his own screen", false, UiCommand::StopAll),
        ("Stop, the back desk", true, UiCommand::StopAll),
        ("said, the back desk", true, voice()),
    ] {
        let b = if back {
            behind(true)
        } else {
            bed(Setup {
                replies: vec![ISO, DOWNLOADING],
                ..Setup::default()
            })
        };
        b.ask(if back { BEHIND } else { ASK });
        b.begins(NAME).await;
        b.turn_ends(|w| is_background(w) == back).await;
        b.s.send(stop);
        b.rests().await;
        // What the Stop itself says and shows.
        tokio::time::sleep(Duration::from_millis(300)).await;
        while b.s.ui.try_recv().is_ok() {}
        b.finishes(NAME);
        b.stays_quiet(case).await;
        let lines = b.sounds.lines();
        assert!(!lines.iter().any(|l| l == READY), "{case}: {lines:?}");
        assert!(!lines.iter().any(|l| l.contains("still running")), "{case}");
        assert!(b.s.notes.titles().is_empty(), "{case}");
        b.s.quit().await;
    }
}

/// A Stop while the turn itself still works ends both.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_during_the_turn_ends_the_wait_too() {
    let b = bed(Setup {
        replies: vec![ISO, DOWNLOADING],
        model_delay: Duration::from_millis(900),
        ..Setup::default()
    });
    b.ask(ASK);
    b.begins(NAME).await;
    b.s.send(UiCommand::StopAll);
    b.rests().await;
    b.finishes(NAME);
    tokio::time::sleep(Duration::from_millis(QUIET)).await;
    assert_eq!(b.sounds.lines(), Vec::<String>::new());
    assert!(b.s.notes.titles().is_empty());
    b.s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_ends_the_wait() {
    let b = bed(Setup {
        replies: vec![ISO, DOWNLOADING],
        ..Setup::default()
    });
    b.ask(ASK);
    b.begins(NAME).await;
    b.turn_ends(|w| w == 0).await;
    let folders = b.folders.clone();
    b.s.quit().await;
    eventually("the watch's end", || folders.watching() == 0).await;
}
