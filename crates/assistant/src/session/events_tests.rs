//! What the fan-out hands to the voice, with a voice that really says it (to
//! nobody): the events wait in the channel, as they do behind the back desk.

use super::*;
use crate::voice::testing::{Spoken, aloud};
use cc_core::traits::Confirm;
use cc_core::workers::BACKGROUND_BASE;
use std::time::Duration;

/// Fan `events` out, all there before it begins, until all is said.
async fn heard(events: Vec<AgentEvent>, lines: usize) -> Vec<String> {
    let (voice, spoken) = aloud();
    let (tx, rx) = mpsc::unbounded_channel();
    for e in events {
        tx.send(e).unwrap();
    }
    drop(tx);
    let after = After {
        retry: None,
        reporter: None,
        narrator: Default::default(),
        waiting: Arc::new(|| false),
        cues: None,
        patience: Patience::default(),
        reminders: None,
        telling: crate::approve::telling().1,
        transfers: None,
    };
    let (ui, _shown) = async_channel::unbounded();
    fan_out(rx, ui, voice, None, None, true, after).await;
    said(&spoken, lines).await
}

/// What was said once there are `lines` of it (or no more comes).
async fn said(spoken: &Spoken, lines: usize) -> Vec<String> {
    let all = async {
        while spoken.lines().len() < lines {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(2), all).await;
    spoken.lines()
}

fn delta(text: &str) -> AgentEvent {
    AgentEvent::ReplyDelta {
        worker: 0,
        text: text.into(),
    }
}

fn reply(worker: WorkerId, text: &str) -> AgentEvent {
    AgentEvent::Reply {
        worker,
        text: text.into(),
    }
}

fn started(prompt: &str) -> AgentEvent {
    AgentEvent::Started {
        worker: 0,
        prompt: prompt.into(),
    }
}

/// A background task ends while an answer is being spoken as it is written:
/// the answer goes on, and then he hears that the task is done.
#[tokio::test]
async fn a_background_end_does_not_cut_the_answer_being_written() {
    let lines = heard(
        vec![
            started("what is a jail?"),
            delta("A jail is "),
            reply(BACKGROUND_BASE, "The ISO is downloaded."),
            delta("a light container."),
            reply(0, "A jail is a light container."),
            AgentEvent::Finished { worker: 0 },
        ],
        2,
    )
    .await;
    assert_eq!(
        lines,
        ["A jail is a light container.", "The ISO is downloaded."]
    );
}

/// An answer spoken as it was written has its place before the next turn's
/// line, also when both wait in the channel. One thread: a line only spawned
/// would run after all of them.
#[tokio::test]
async fn a_streamed_answer_is_heard_before_the_next_promise() {
    let promise = "I'll find it and tell you when it's ready.";
    let lines = heard(
        vec![
            started("what time is it in Tokyo?"),
            delta("It is noon in Tokyo."),
            reply(0, "It is noon in Tokyo."),
            AgentEvent::Finished { worker: 0 },
            started("find the ISO"),
            AgentEvent::ToolOutput {
                worker: 0,
                name: "background".into(),
                message: String::new(),
                files: vec![],
                confirm: Confirm::Say(promise.into()),
            },
            AgentEvent::Finished { worker: 0 },
        ],
        2,
    )
    .await;
    assert_eq!(lines, ["It is noon in Tokyo.", promise]);
}

/// The Stop comes right after the line was found to hold.
#[tokio::test]
async fn a_stop_while_a_line_is_handed_over_silences_it() {
    let (voice, spoken) = aloud();
    let decided = Decided::on_his_screen(voice.stops());
    say(&voice, None, decided, |v| {
        voice.stop();
        async move { v.speak(HERE_INSTEAD).await }
    });
    // The next line is said, so the one before it had its turn.
    voice.speak("All done.").await;
    assert_eq!(said(&spoken, 1).await, ["All done."]);
}

/// The same as the answer begins to be spoken: nothing of it is.
#[tokio::test]
async fn a_stop_as_the_answer_begins_silences_it() {
    let (voice, spoken) = aloud();
    let now = voice.unless_stopped_since(0).unwrap();
    voice.stop();
    now.reply_delta("It is noon in Tokyo.");
    voice.end_stream();
    voice.speak("All done.").await;
    assert_eq!(said(&spoken, 1).await, ["All done."]);
    assert!(voice.unless_stopped_since(0).is_none());
}

/// An answer that may be out of date before it is said is not spoken as it is
/// written: "It is downloading." never, and what he asked for once it is there.
#[tokio::test]
async fn the_answer_of_a_download_is_not_spoken_as_it_is_written() {
    use crate::transfers::{TransferHost, Transfers, Ways};
    use cc_core::testing::{MockFolders, MockLauncher};
    use cc_core::traits::FileEvent;
    use cc_core::transfer::Rules;

    let (voice, spoken) = aloud();
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("Downloads");
    std::fs::create_dir(&folder).unwrap();
    let folders = Arc::new(MockFolders::default());
    let host = TransferHost {
        watcher: folders.clone(),
        folders: vec![folder.clone()],
        home: Some(home.path().to_path_buf()),
        rules: Some(Rules {
            settle: Duration::from_millis(50),
            ..Rules::default()
        }),
    };
    let (ui, _shown) = async_channel::unbounded();
    let (told, telling) = crate::approve::telling();
    let ways = Ways {
        voice: voice.clone(),
        ui: ui.clone(),
        launcher: Arc::new(MockLauncher::default()),
        notifier: None,
        told,
        quiet: Arc::new(|| true),
    };
    let transfers = Transfers::new(host, &Default::default(), ways);
    let after = After {
        retry: None,
        reporter: None,
        narrator: Default::default(),
        waiting: Arc::new(|| false),
        cues: None,
        patience: Patience::default(),
        reminders: None,
        telling,
        transfers: Some(transfers),
    };
    let (tx, rx) = mpsc::unbounded_channel();
    let step = r#"{"action":"click","x":0.5,"y":0.5,"message":"Download the ISO"}"#;
    for event in [
        started("download the ISO"),
        AgentEvent::Planned {
            worker: 0,
            action: serde_json::from_str(step).unwrap(),
            at: None,
            plan: StepPlan::Runs,
        },
        delta("It is downloading."),
        reply(0, "It is downloading."),
        AgentEvent::Finished { worker: 0 },
    ] {
        tx.send(event).unwrap();
    }
    let _fan = tokio::spawn(fan_out(rx, ui, voice, None, None, true, after));
    while folders.watching() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (path, size) = (folder.join("x.iso"), 5);
    folders.happen(FileEvent::Created {
        path: path.clone(),
        size,
    });
    folders.happen(FileEvent::Closed { path, size });
    assert_eq!(said(&spoken, 1).await, ["Your ISO download is ready."]);
}
