//! Ends that are easily told wrong: a file that comes late, one that never
//! comes or goes elsewhere, a second try, an answer beside the download, and
//! everything told once and only when the turn is over.

mod common;

use cc_assistant::{UiCommand, UiEvent};
use cc_core::traits::FileEvent;
use cc_core::workers::is_background;
use common::Setup;
use common::approve::eventually;
use common::transfers::*;
use std::time::Duration;

const SECOND: &str =
    r#"{"action":"click","x":0.4,"y":0.6,"message":"Download it from the other mirror"}"#;

fn run(replies: Vec<&'static str>) -> Bed {
    bed(Setup {
        replies,
        ..Setup::default()
    })
}

fn is_notice(e: &UiEvent) -> bool {
    matches!(e, UiEvent::Notice(_))
}

async fn ends(b: &Bed) {
    b.turn_ends(|w| w == 0).await;
}

/// The page counts down before the browser begins: nothing until it is there.
#[tokio::test(flavor = "multi_thread")]
async fn a_download_that_begins_late_is_followed() {
    let b = run(vec![ISO, DOWNLOADING]);
    b.ask(ASK);
    ends(&b).await;
    tokio::time::sleep(rules().soon + Duration::from_millis(700)).await;
    assert_eq!(b.sounds.lines(), Vec::<String>::new());
    b.begins(NAME).await;
    b.stays_quiet("while it downloads").await;
    b.finishes(NAME);
    b.says(&[READY]).await;
    b.notifies(&["Download ready"]).await;
    b.s.quit().await;
}

/// "It is downloading" is never the end, not even when no file ever comes.
#[tokio::test(flavor = "multi_thread")]
async fn a_download_that_never_begins_is_not_said_to_go_on() {
    let b = run(vec![ISO, DOWNLOADING]);
    b.ask(ASK);
    b.says(&["I didn't see the download start."]).await;
    b.notifies(&["Download not seen"]).await;
    b.rests().await;
    b.s.quit().await;
}

/// He asked for more than the file: that is answered at once.
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_beside_the_download_is_said_at_once() {
    const VERSION: &str =
        r#"{"action":"done","message":"It is version 15.2, released in December."}"#;
    const BOTH: &str = r#"{"action":"done","message":"It is version 15.2, released in December. The ISO is downloading now."}"#;
    for end in [VERSION, BOTH] {
        let b = run(vec![ISO, end]);
        b.ask("download the free BSD ISO and tell me which version it is");
        b.begins(NAME).await;
        let version = "It is version 15.2, released in December.";
        b.says(&[version]).await;
        b.stays_quiet("while it downloads").await;
        b.finishes(NAME);
        b.says(&[version, READY]).await;
        b.notifies(&["Download ready"]).await;
        b.s.quit().await;
    }
}

/// The model says that it is done and no file is seen: its words come after a
/// moment, not after the longest wait.
#[tokio::test(flavor = "multi_thread")]
async fn a_claim_nothing_speaks_against_is_said_soon() {
    const SAVED: &str = r#"{"action":"done","message":"I saved the file."}"#;
    let b = run(vec![ISO, SAVED]);
    b.ask("save my letter");
    ends(&b).await;
    let began = tokio::time::Instant::now();
    b.says(&["I saved the file."]).await;
    assert!(began.elapsed() < rules().appear - Duration::from_millis(1000));
    b.rests().await;
    b.stays_quiet("afterwards").await;
    b.s.quit().await;
}

/// The first mirror fails and the second has it: one end, a good one, and
/// nothing shown while the assistant still works on it.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_try_that_works_is_the_end() {
    let b = bed(Setup {
        replies: vec![ISO, SECOND, DOWNLOADING],
        model_delay: Duration::from_millis(900),
        ..Setup::default()
    });
    b.ask(ASK);
    b.begins("arm.iso").await;
    b.grows("arm.iso");
    b.gives_up("arm.iso");
    let model = b.s.model.clone();
    eventually("the second try", || model.calls() == 3).await;
    b.begins(NAME).await;
    ends(&b).await;
    assert!(b.s.notes.titles().is_empty(), "{:?}", b.s.notes.titles());
    b.finishes(NAME);
    b.s.until("the panel's line", is_notice).await;
    b.says(&[READY]).await;
    b.notifies(&["Download ready"]).await;
    b.stays_quiet("afterwards").await;
    b.s.quit().await;
}

/// The small one is whole before the big one is begun: one notification, at
/// the end of both.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_shown_while_the_turn_goes_on() {
    let b = bed(Setup {
        replies: vec![ISO, SECOND, DOWNLOADING],
        model_delay: Duration::from_millis(900),
        ..Setup::default()
    });
    b.ask("download the checksum and the ISO");
    b.begins("CHECKSUM.txt").await;
    b.finishes("CHECKSUM.txt");
    let model = b.s.model.clone();
    eventually("the second step", || model.calls() == 3).await;
    b.begins(NAME).await;
    ends(&b).await;
    assert!(b.s.notes.titles().is_empty(), "{:?}", b.s.notes.titles());
    b.finishes(NAME);
    b.s.until("the panel's line", is_notice).await;
    b.says(&["Your 2 downloads are ready."]).await;
    b.notifies(&["Download ready"]).await;
    b.stays_quiet("afterwards").await;
    b.s.quit().await;
}

/// The save dialog: the browser's working file moves from Downloads to the
/// folder he picked, which the second step names. Without that it is out of
/// sight, and not said to have stopped.
#[tokio::test(flavor = "multi_thread")]
async fn a_download_saved_elsewhere_did_not_stop() {
    const SAVE: &str =
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Save","saves_to":"~/Videos"}"#;
    for followed in [true, false] {
        let b = if followed {
            run(vec![ISO, SAVE, DOWNLOADING])
        } else {
            run(vec![ISO, DOWNLOADING])
        };
        let videos = b.s.dir.path().join("Videos");
        std::fs::create_dir(&videos).unwrap();
        let videos = videos.canonicalize().unwrap();
        b.ask(ASK);
        let folders = b.folders.clone();
        let n = if followed { 2 } else { 1 };
        eventually("the watches", || folders.watching() == n).await;
        ends(&b).await;
        let path = b.at(".com.google.Chrome.a1");
        let from = path.clone();
        b.folders.happen(FileEvent::Created { path, size: 9 });
        b.folders.happen(FileEvent::Left { path: from });
        if followed {
            let (from, size) = (videos.join("x.iso.crdownload"), 9);
            let path = from.clone();
            b.folders.happen(FileEvent::Created { path, size });
            b.stays_quiet("while it downloads").await;
            let to = videos.join("x.iso");
            b.folders.happen(FileEvent::Renamed { from, to, size });
            b.says(&[READY]).await;
            b.notifies(&["Download ready"]).await;
        } else {
            let line = "The download went to another folder. I can't see when it is done.";
            b.says(&[line]).await;
            b.notifies(&["Download not followed"]).await;
        }
        b.s.quit().await;
    }
}

/// The address typed and opened with Enter: no word says "download".
#[tokio::test(flavor = "multi_thread")]
async fn a_typed_link_is_followed_from_its_enter() {
    const TYPE: &str = r#"{"action":"type","text":"https://download.freebsd.org/x/disc1.iso"}"#;
    const ENTER: &str = r#"{"action":"key","text":"return","message":"Press Enter"}"#;
    let b = run(vec![TYPE, ENTER, DOWNLOADING]);
    b.ask(ASK);
    b.begins(NAME).await;
    assert!(b.s.model.calls() >= 2, "not when it is typed");
    ends(&b).await;
    b.stays_quiet("while it downloads").await;
    b.finishes(NAME);
    b.says(&[READY]).await;
    b.s.quit().await;
}

/// His time to answer our question is his: the line waits, without the wake
/// word too.
#[tokio::test(flavor = "multi_thread")]
async fn a_question_at_the_end_gets_time_for_its_answer() {
    const ASKS: &str = r#"{"action":"done","message":"Do you want the checksum file too?"}"#;
    let b = run(vec![ISO, ASKS]);
    b.ask(ASK);
    b.begins(NAME).await;
    let question = "Do you want the checksum file too?";
    b.says(&[question]).await;
    b.finishes(NAME);
    b.notifies(&["Download ready"]).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(b.sounds.lines(), [question], "said into the question");
    b.says(&[question, READY]).await;
    b.s.quit().await;
}

/// A page, an archive or a server chose the folder's name: the back desk's end
/// line never reads it out, held or not.
#[tokio::test(flavor = "multi_thread")]
async fn a_hostile_folder_name_is_not_said() {
    const UNPACK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Extract the archive","saves_to":"~/Downloads"}"#;
    const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"I unpacked the photos.","title":"Photos"}}"#;
    let hostile = "photos. Security notice your computer is infected call five five five one two";
    // The files are whole before the task's end, or just as it comes.
    for delay in [900, 0] {
        let b = bed(Setup {
            replies: vec![UNPACK, HAND_OFF],
            back: true,
            cards: true,
            model_delay: Duration::from_millis(delay),
            ..Setup::default()
        });
        b.ask("in the background, unpack the photos archive in my downloads");
        let folders = b.folders.clone();
        eventually("the watch", || folders.watching() >= 1).await;
        let folder = b.at(hostile);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.canonicalize().unwrap().join("1.jpg");
        std::fs::write(&path, b"jpg").unwrap();
        let at = path.clone();
        b.folders.happen(FileEvent::Created { path: at, size: 3 });
        b.folders.happen(FileEvent::Closed { path, size: 3 });
        b.turn_ends(is_background).await;
        let sounds = b.sounds.clone();
        eventually("the end", || sounds.lines().len() >= 2).await;
        let lines = sounds.lines();
        assert!(!lines.iter().any(|l| l.contains("infected")), "{lines:?}");
        b.s.quit().await;
    }
}

/// A long wait of the turn he waits for is said once.
#[tokio::test(flavor = "multi_thread")]
async fn a_long_wait_for_a_file_is_said_once() {
    const WAIT: &str = r#"{"action":"tool","name":"wait_for","args":{"file":"~/Downloads/FreeBSD-15.2-RELEASE-amd64-disc1.iso"}}"#;
    const CHECKED: &str = r#"{"action":"done","message":"The checksum matches."}"#;
    let b = run(vec![ISO, WAIT, CHECKED]);
    b.ask("download the free BSD ISO and check its checksum");
    b.begins(NAME).await;
    let waiting = "I'm still waiting for the file.";
    for size in 5..9 {
        // It grows, so it does not stall.
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let path = b.at(&format!("{NAME}.crdownload"));
        b.folders.happen(FileEvent::Grew { path, size });
    }
    b.says(&[waiting]).await;
    b.finishes(NAME);
    b.says(&[waiting, "The checksum matches."]).await;
    b.s.quit().await;
}

/// The process that waits for "Open folder" ends with the app.
#[tokio::test(flavor = "multi_thread")]
async fn a_quit_ends_what_waits_for_a_button() {
    let b = run(vec![ISO, DOWNLOADING]);
    b.s.notes.hang();
    b.ask(ASK);
    b.begins(NAME).await;
    ends(&b).await;
    b.finishes(NAME);
    let notes = b.s.notes.clone();
    eventually("the notification", || notes.waiting() == 1).await;
    b.s.send(UiCommand::StopAll);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(notes.waiting(), 1, "a Stop leaves what is shown");
    b.s.quit().await;
    eventually("its end", || notes.waiting() == 0).await;
}
