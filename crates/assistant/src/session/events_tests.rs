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

/// A fan-out with a download's files made up.
struct Download {
    folders: Arc<cc_core::testing::MockFolders>,
    home: tempfile::TempDir,
    spoken: Arc<Spoken>,
    events: mpsc::UnboundedSender<AgentEvent>,
}

impl Download {
    /// `appear`: how long after the step a file may come.
    fn new(appear: Duration) -> Self {
        use crate::transfers::{TransferHost, Transfers, Ways};
        use cc_core::transfer::Rules;
        let (voice, spoken) = aloud();
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("Downloads");
        std::fs::create_dir(&folder).unwrap();
        let folders = Arc::new(cc_core::testing::MockFolders::default());
        let host = TransferHost {
            watcher: folders.clone(),
            folders: vec![folder],
            home: Some(home.path().to_path_buf()),
            rules: Some(Rules {
                appear,
                settle: Duration::from_millis(50),
                ..Rules::default()
            }),
        };
        let (ui, shown) = async_channel::unbounded();
        let (told, telling) = crate::approve::telling();
        let ways = Ways {
            voice: voice.clone(),
            ui: ui.clone(),
            launcher: Arc::new(cc_core::testing::MockLauncher::default()),
            notifier: None,
            told,
            quiet: Arc::new(|| true),
        };
        let transfers = Transfers::new(host, &Default::default(), ways, Default::default());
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
        let (events, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let _shown = shown;
            fan_out(rx, ui, voice, None, None, true, after).await;
        });
        Self {
            folders,
            home,
            spoken,
            events,
        }
    }

    /// The step that downloads, then `rest`.
    fn send(&self, rest: Vec<AgentEvent>) {
        let step = r#"{"action":"click","x":0.5,"y":0.5,"message":"Download the ISO"}"#;
        let action: cc_core::Action = serde_json::from_str(step).unwrap();
        let planned = AgentEvent::Planned {
            worker: 0,
            action: action.clone(),
            at: None,
            plan: StepPlan::Runs,
        };
        let ran = AgentEvent::Executed { worker: 0, action };
        for event in [planned, ran].into_iter().chain(rest) {
            self.events.send(event).unwrap();
        }
    }

    async fn watching(&self, n: usize) {
        while self.folders.watching() != n {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

/// An answer that may be out of date before it is said is not spoken as it is
/// written: "It is downloading." never, and what he asked for once it is there.
#[tokio::test]
async fn the_answer_of_a_download_is_not_spoken_as_it_is_written() {
    use cc_core::traits::FileEvent;
    let d = Download::new(Duration::from_secs(90));
    d.events.send(started("download the ISO")).unwrap();
    d.send(vec![
        delta("It is downloading."),
        reply(0, "It is downloading."),
        AgentEvent::Finished { worker: 0 },
    ]);
    d.watching(1).await;
    let (path, size) = (d.home.path().join("Downloads/x.iso"), 5);
    d.folders.happen(FileEvent::Created {
        path: path.clone(),
        size,
    });
    d.folders.happen(FileEvent::Closed { path, size });
    assert_eq!(said(&d.spoken, 1).await, ["Your ISO download is ready."]);
}

/// The step brought nothing, which is known in the middle of the answer: all
/// of the answer is said, not the end of it.
#[tokio::test]
async fn an_answer_is_said_whole_when_the_wait_ends_while_it_is_written() {
    let d = Download::new(Duration::from_millis(100));
    d.events.send(started("download the ISO")).unwrap();
    d.send(vec![delta("The site is down. ")]);
    d.watching(1).await;
    d.watching(0).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let whole = "The site is down. Try again later.";
    for event in [
        delta("Try again later."),
        reply(0, whole),
        AgentEvent::Finished { worker: 0 },
    ] {
        d.events.send(event).unwrap();
    }
    let text = said(&d.spoken, 2).await.join(" ");
    assert_eq!(text, whole);
}
