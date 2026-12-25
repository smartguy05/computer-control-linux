//! The back desk under a download: its browser stays open until the files are
//! whole, and each task has its own end and card.

mod common;

use cc_assistant::{UiCommand, UiEvent};
use cc_core::testing::BackCall;
use cc_core::traits::FileEvent;
use cc_core::workers::is_background;
use common::Setup;
use common::approve::eventually;
use common::transfers::*;

const WORKING: &str = "Okay, I'm working on that in the background.";
const FERRY: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"The next ferry is at 14:10.","title":"Ferry","url":"https://a.example/ferry"}}"#;
const ISO_IS_THERE: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"I downloaded the FreeBSD ISO.","title":"FreeBSD","url":"https://www.freebsd.org/where/"}}"#;

fn behind(replies: Vec<&'static str>) -> Bed {
    bed(Setup {
        replies,
        back: true,
        cards: true,
        ..Setup::default()
    })
}

async fn card(b: &Bed, name: &str) -> (u64, Vec<String>) {
    let card = |e: &UiEvent| matches!(e, UiEvent::HandOff { title, .. } if title == name);
    match b.s.until(name, card).await {
        UiEvent::HandOff { id, buttons, .. } => (id, buttons),
        _ => unreachable!(),
    }
}

/// The step's words do not say that it downloads: nothing is told of it, but
/// a card never closes the browser that still writes.
#[tokio::test(flavor = "multi_thread")]
async fn a_card_never_closes_the_browser_under_a_download() {
    const BLUE: &str =
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the big blue picture"}"#;
    let b = behind(vec![BLUE, FERRY]);
    b.ask("in the background, find the next ferry");
    let back = b.s.back.clone();
    eventually("the task", || back.calls().contains(&BackCall::BeginTask)).await;
    let partial = b.at("x.iso.part");
    std::fs::write(&partial, b"half").unwrap();
    let path = partial.clone();
    b.folders.happen(FileEvent::Created { path, size: 4 });
    let (id, _) = card(&b, "Done: Ferry").await;
    b.turn_ends(is_background).await;
    let button = "dismiss".to_string();
    b.s.send(UiCommand::Card { id, button });
    b.stays_quiet("while it writes").await;
    let let_go = |c: &BackCall| matches!(c, BackCall::FinishTask | BackCall::ReleaseTask);
    assert!(!back.calls().iter().any(let_go), "{:?}", back.calls());
    std::fs::remove_file(&partial).unwrap();
    b.folders.happen(FileEvent::Removed { path: partial });
    eventually("the back desk let go", || back.calls().iter().any(let_go)).await;
    b.rests().await;
    b.says(&[WORKING, "The next ferry is at 14:10."]).await;
    assert!(b.s.notes.titles().is_empty(), "nothing is told of it");
    b.s.quit().await;
}

/// The file was whole before its task's end came to be said: one end, the
/// task's own, with the file on its card.
#[tokio::test(flavor = "multi_thread")]
async fn a_download_that_beat_its_tasks_end_is_told_once() {
    let folders = |b: &Bed| b.folders.watching();
    let b = bed(Setup {
        replies: vec![ISO, ISO_IS_THERE],
        back: true,
        cards: true,
        model_delay: std::time::Duration::from_millis(900),
        ..Setup::default()
    });
    b.ask("in the background, download the free BSD ISO");
    b.begins(NAME).await;
    b.finishes(NAME);
    let (_, buttons) = card(&b, "Done: FreeBSD").await;
    assert_eq!(buttons[0], "show=Show the file", "{buttons:?}");
    let own = "I downloaded the FreeBSD ISO. It is in your Downloads folder.";
    b.says(&[WORKING, own]).await;
    b.notifies(&["Download ready"]).await;
    assert_eq!(folders(&b), 0);
    b.stays_quiet("afterwards").await;
    b.s.quit().await;
}

/// A second task that ends while the first one's download goes on has its own
/// end and card; the download's come when it is done, with its own words.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_tasks_end_is_not_the_first_ones_download() {
    const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"The ISO is downloading.","title":"FreeBSD"}}"#;
    let b = behind(vec![ISO, HAND_OFF, FERRY]);
    b.ask("in the background, download the free BSD ISO");
    b.begins(NAME).await;
    b.turn_ends(is_background).await;
    b.ask("in the background, find the next ferry");
    let (_, buttons) = card(&b, "Done: Ferry").await;
    assert_eq!(buttons[0], "show=Open the page", "{buttons:?}");
    let ferry = "The next ferry is at 14:10.";
    b.says(&[WORKING, WORKING, ferry]).await;
    b.turn_ends(is_background).await;
    let begun = |c: &&BackCall| matches!(c, BackCall::BeginTask);
    assert_eq!(
        b.s.back.calls().iter().filter(begun).count(),
        1,
        "a new task would close the browser"
    );
    b.finishes(NAME);
    let (_, buttons) = card(&b, "Done: FreeBSD").await;
    assert_eq!(buttons[0], "show=Show the file", "{buttons:?}");
    b.says(&[WORKING, WORKING, ferry, READY]).await;
    b.s.quit().await;
}

/// The chip still counts a task that only waits for its download.
#[tokio::test(flavor = "multi_thread")]
async fn the_chip_rests_at_the_real_end() {
    let b = behind(vec![ISO, ISO_IS_THERE]);
    b.ask("in the background, download the free BSD ISO");
    b.begins(NAME).await;
    b.turn_ends(is_background).await;
    let count = |n| move |e: &UiEvent| matches!(e, UiEvent::Background(c) if *c == n);
    b.s.until("one goes on", count(1)).await;
    assert!(b.s.none_within(QUIET, count(0)).await, "it rests already");
    b.finishes(NAME);
    b.s.until("none", count(0)).await;
    b.s.quit().await;
}

/// The model takes the background by itself, with wording of its own.
const START: &str = r#"{"action":"tool","name":"background","args":{"request":"Download the newest FreeBSD installer image.","title":"download the free BSD ISO"}}"#;
const PROMISE: &str = "I'll download the free BSD ISO and tell you when it's ready.";

/// "… and tell you when it's ready": that is kept, in his own words.
#[tokio::test(flavor = "multi_thread")]
async fn the_promise_is_kept() {
    const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"The ISO is downloading.","title":"FreeBSD"}}"#;
    let b = behind(vec![START, ISO, HAND_OFF]);
    b.ask(ASK);
    b.begins(NAME).await;
    b.turn_ends(is_background).await;
    b.stays_quiet("while it downloads").await;
    b.finishes(NAME);
    b.says(&[PROMISE, READY]).await;
    b.s.quit().await;
}

/// His whole run of 2026-12-24: taken to the background, brought to his
/// screen, and the click there.
#[tokio::test(flavor = "multi_thread")]
async fn it_is_kept_on_his_screen_too() {
    const LOOKS: &str = r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":-300}"#;
    let b = bed(Setup {
        // The background task is asking for its first step as it is brought here.
        replies: vec![START, LOOKS, ISO, DOWNLOADING],
        back: true,
        cards: true,
        model_delay: std::time::Duration::from_millis(500),
        ..Setup::default()
    });
    b.ask(ASK);
    b.says(&[PROMISE]).await;
    let begun = |e: &cc_core::AgentEvent| matches!(e, cc_core::AgentEvent::Started { worker, .. } if is_background(*worker));
    b.s.agent("the background task", begun).await;
    let model = b.s.model.clone();
    eventually("its first step", || model.calls() == 2).await;
    b.ask("Actually do that here instead of the background.");
    b.begins(NAME).await;
    b.turn_ends(|w| w == 0).await;
    b.finishes(NAME);
    b.says(&[PROMISE, READY]).await;
    b.notifies(&["Download ready"]).await;
    b.s.quit().await;
}
