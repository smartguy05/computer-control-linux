//! Copies and commands, several of one task, and steps that wait for his yes.

mod common;

use cc_assistant::{UiCommand, UiEvent};
use cc_core::config::ConfirmPolicy;
use cc_core::session::Decision;
use cc_core::traits::FileEvent;
use common::Setup;
use common::approve::eventually;
use common::transfers::*;
use std::path::PathBuf;
use std::time::Duration;

const PASTE: &str =
    r#"{"action":"key","text":"ctrl+v","message":"Paste the photos","saves_to":"~/Backup"}"#;
const COPYING: &str = r#"{"action":"done","message":"Your photos are copying."}"#;

fn copied(b: &Bed, path: PathBuf) {
    let (at, size) = (path.clone(), 5);
    b.folders.happen(FileEvent::Created { path: at, size: 0 });
    b.folders.happen(FileEvent::Closed { path, size });
}

async fn ends(b: &Bed) {
    b.turn_ends(|w| w == 0).await;
}

/// Many files into a folder the step names: one end, with their number.
#[tokio::test(flavor = "multi_thread")]
async fn a_copy_of_many_files_is_told_once() {
    let b = bed(Setup {
        replies: vec![PASTE, COPYING],
        ..Setup::default()
    });
    let backup = b.s.dir.path().join("Backup");
    std::fs::create_dir(&backup).unwrap();
    let backup = backup.canonicalize().unwrap();
    b.ask("copy my photos to the backup folder");
    let folders = b.folders.clone();
    eventually("the watch", || folders.watching() == 1).await;
    assert_eq!(b.folders.watched(), [vec![backup.clone()]]);
    for n in 0..12 {
        copied(&b, backup.join("Trip").join(format!("{n}.jpg")));
    }
    ends(&b).await;
    b.says(&["Your 12 files are copied."]).await;
    b.notifies(&["Copy finished"]).await;
    assert_eq!(b.s.notes.all()[0].1, "In your Trip folder: 12 files");
    b.s.quit().await;
}

/// A command starts once Enter runs it, however long the model takes to
/// press it, and into a folder it makes itself.
#[tokio::test(flavor = "multi_thread")]
async fn a_typed_command_is_followed_from_its_enter() {
    const TYPE: &str = r#"{"action":"type","text":"cp -r ~/Photos ~/New"}"#;
    const ENTER: &str = r#"{"action":"key","text":"return","message":"Press Enter"}"#;
    let b = bed(Setup {
        replies: vec![TYPE, ENTER, COPYING],
        ..Setup::default()
    });
    b.ask("copy my photos to a new folder");
    let folders = b.folders.clone();
    eventually("the watch", || folders.watching() == 1).await;
    assert_eq!(b.s.model.calls(), 2, "not when it is typed");
    let home = b.s.dir.path().canonicalize().unwrap();
    // Something else in his home folder is not the copy's.
    copied(&b, home.join("notes.txt"));
    copied(&b, home.join("New").join("1.jpg"));
    ends(&b).await;
    b.says(&["Your file is copied."]).await;
    b.s.quit().await;
}

/// Two downloads of one task: one end, for both.
#[tokio::test(flavor = "multi_thread")]
async fn two_downloads_of_a_task_have_one_end() {
    const SUM: &str =
        r#"{"action":"click","x":0.4,"y":0.6,"message":"Download the checksum file"}"#;
    const BOTH: &str = r#"{"action":"done","message":"Both are downloading."}"#;
    let b = bed(Setup {
        replies: vec![ISO, SUM, BOTH],
        ..Setup::default()
    });
    b.ask("download the free BSD ISO and its checksum");
    b.begins("disc1.iso").await;
    let model = b.s.model.clone();
    eventually("the second step", || model.calls() >= 2).await;
    b.begins("CHECKSUM.txt").await;
    ends(&b).await;
    b.finishes("CHECKSUM.txt");
    b.stays_quiet("one still goes on").await;
    b.finishes("disc1.iso");
    b.says(&["Your 2 downloads are ready."]).await;
    b.notifies(&["Download ready"]).await;
    b.s.quit().await;
}

/// He did not ask for a download: the step waits for his yes, longer than a
/// file may take to come, and is followed from there.
#[tokio::test(flavor = "multi_thread")]
async fn a_step_that_waited_for_his_yes_is_followed() {
    for yes in [true, false] {
        const NO: &str = r#"{"action":"done","message":"I left it."}"#;
        let b = bed(Setup {
            replies: vec![ISO, if yes { DOWNLOADING } else { NO }],
            confirm: Some(ConfirmPolicy::Every),
            ..Setup::default()
        });
        b.ask("get me BSD");
        let card = |e: &UiEvent| matches!(e, UiEvent::Confirm { .. } | UiEvent::Review { .. });
        let (UiEvent::Confirm { id, .. } | UiEvent::Review { id, .. }) =
            b.s.until("the question", card).await
        else {
            unreachable!()
        };
        tokio::time::sleep(rules().appear + Duration::from_millis(300)).await;
        let decision = if yes { Decision::Run } else { Decision::Skip };
        b.s.send(UiCommand::Confirm { id, decision });
        if yes {
            b.begins(NAME).await;
            ends(&b).await;
            b.finishes(NAME);
            b.says(&["Your download is ready."]).await;
        } else {
            b.says(&["I left it."]).await;
            b.rests().await;
            assert!(b.s.notes.titles().is_empty());
        }
        b.s.quit().await;
    }
}

/// The end waits behind another request: a Stop then silences it too.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_silences_an_end_that_waits_to_be_said() {
    const NOON: &str = r#"{"action":"done","message":"It is noon."}"#;
    let b = bed(Setup {
        replies: vec![ISO, DOWNLOADING, NOON],
        model_delay: Duration::from_millis(900),
        ..Setup::default()
    });
    b.ask(ASK);
    b.begins(NAME).await;
    ends(&b).await;
    b.ask("what time is it");
    let model = b.s.model.clone();
    eventually("the second turn", || model.calls() == 3).await;
    b.finishes(NAME);
    b.notifies(&["Download ready"]).await;
    b.s.send(UiCommand::StopAll);
    tokio::time::sleep(Duration::from_millis(QUIET)).await;
    assert_eq!(b.sounds.lines(), Vec::<String>::new());
    b.s.quit().await;
}

/// The model says how far it is, while the file became whole meanwhile.
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_that_is_out_of_date_is_not_said() {
    let b = bed(Setup {
        replies: vec![ISO, DOWNLOADING],
        model_delay: Duration::from_millis(900),
        ..Setup::default()
    });
    b.ask(ASK);
    b.begins(NAME).await;
    b.finishes(NAME);
    b.says(&[READY]).await;
    b.notifies(&["Download ready"]).await;
    b.s.quit().await;
}
