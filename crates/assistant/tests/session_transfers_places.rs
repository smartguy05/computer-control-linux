//! His downloads folder is his wherever it is and however it is spelled: a
//! home folder behind a link, one that Windows calls `\\?\C:\Users\…`, and
//! Downloads moved to another disk. And the app where nothing tells it of files
//! yet.

mod common;

use cc_assistant::UiEvent;
use cc_core::config::{ConfirmPolicy, VoiceMode};
use cc_core::workers::is_background;
use common::Setup;
use common::transfers::*;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

#[tokio::test(flavor = "multi_thread")]
async fn the_notification_says_his_downloads_folder_wherever_that_is() {
    for his in [His::AtHome, His::Respelled, His::Moved] {
        let b = bed(Setup {
            replies: vec![ISO, DOWNLOADING],
            his,
            ..Setup::default()
        });
        b.ask(ASK);
        b.begins(NAME).await;
        b.turn_ends(|w| w == 0).await;
        b.finishes(NAME);
        b.says(&[READY]).await;
        b.notifies(&["Download ready"]).await;
        let body = b.s.notes.all().remove(0).1;
        assert_eq!(body, format!("In your Downloads folder: {NAME}"), "{his:?}");
        b.s.quit().await;
    }
}

/// The background task's card can show the file there too.
#[tokio::test(flavor = "multi_thread")]
async fn a_background_tasks_card_has_the_file_wherever_it_is() {
    const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"The FreeBSD 15.2 ISO is downloading.","title":"FreeBSD"}}"#;
    for his in [His::AtHome, His::Respelled, His::Moved] {
        let b = bed(Setup {
            replies: vec![ISO, HAND_OFF],
            back: true,
            cards: true,
            his,
            ..Setup::default()
        });
        b.ask("in the background, download the free BSD ISO");
        b.begins(NAME).await;
        b.turn_ends(is_background).await;
        b.finishes(NAME);
        let card = |e: &UiEvent| matches!(e, UiEvent::HandOff { .. });
        let UiEvent::HandOff { buttons, .. } = b.s.until("the card", card).await else {
            unreachable!()
        };
        assert_eq!(buttons[0], "show=Show the file", "{his:?}: {buttons:?}");
        b.s.quit().await;
    }
}

/// An older file of the same name is there: the model must not be told that the
/// one it waits for is. The browser gives the new one another name.
#[tokio::test(flavor = "multi_thread")]
async fn an_older_file_is_not_the_one_that_is_waited_for() {
    const WAIT: &str = r#"{"action":"tool","name":"wait_for","args":{"file":"~/Downloads/FreeBSD-15.2-RELEASE-amd64-disc1.iso"}}"#;
    const CHECKED: &str = r#"{"action":"done","message":"I checked it."}"#;
    for his in [His::AtHome, His::Respelled] {
        let b = bed(Setup {
            replies: vec![ISO, WAIT, CHECKED],
            // So that the old file is there before the step.
            model_delay: Duration::from_millis(300),
            his,
            ..Setup::default()
        });
        std::fs::write(b.at(NAME), b"old").unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        let file = std::fs::File::options()
            .write(true)
            .open(b.at(NAME))
            .unwrap();
        file.set_modified(old).unwrap();
        b.ask(ASK);
        let again = "FreeBSD-15.2-RELEASE-amd64-disc1 (1).iso";
        b.begins(again).await;
        b.turn_ends(|w| w == 0).await;
        let told = b.s.model.requests.lock().unwrap()[2].user.clone();
        let there = "is completely there";
        assert!(!told.contains(there), "{his:?}: {told}");
        b.s.quit().await;
    }
}

/// Where nothing tells the app of files (`Parts::with_transfers` not called:
/// ccwin, until it has a watcher on `ReadDirectoryChangesW`) all is as it was
/// before, on every system: the turn's own words are said at once, the model is
/// not told that the app will tell him, and it has no `wait_for`.
#[tokio::test(flavor = "multi_thread")]
async fn without_a_watcher_the_turns_own_words_are_said_at_once() {
    let sounds = Arc::new(cc_assistant::voice::RecordingSounds::default());
    let s = common::start(Setup {
        replies: vec![ISO, DOWNLOADING],
        control: true,
        confirm: Some(ConfirmPolicy::Never),
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        folders: None,
        ..Setup::default()
    });
    s.send(cc_assistant::UiCommand::Submit(ASK.into()));
    let told = "The FreeBSD 15.2 ISO is downloading in Chrome, with about a minute remaining.";
    common::approve::eventually("the end", || !sounds.lines().is_empty()).await;
    assert_eq!(sounds.lines(), [told]);
    let system = s.model.requests.lock().unwrap()[0].system.clone();
    assert!(!system.contains("wait_for"), "{system}");
    assert!(!system.contains("the app tells the user when"), "{system}");
    assert!(s.notes.titles().is_empty(), "{:?}", s.notes.titles());
    s.quit().await;
}
