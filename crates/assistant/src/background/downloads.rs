//! What a background task downloaded, from the hub's side: whether its own
//! steps downloaded anything (only then is a file in his downloads folder
//! taken as its result: he keeps working while it runs, and his own
//! downloads are not its result), and a download still being written when it
//! hands off (the back desk's browser must not be closed under it).

use cc_core::action::risk::is_file_link;
use cc_core::{Action, ActionKind, AgentEvent};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How often a download still going is looked at.
pub const POLL: Duration = Duration::from_secs(2);
/// A download whose file has not grown for this long has stopped.
pub const STALLED: Duration = Duration::from_secs(30 * 60);

/// Said at the end when its download is still going.
pub const STILL_GOING: &str = "Your download is still going. I'll tell you when it's done.";
/// Said when that download stopped before it finished.
pub const STOPPED: &str = "Your download stopped before it finished.";

/// The current task's downloads.
#[derive(Default)]
pub struct TaskFiles {
    /// Its own steps downloaded or saved something.
    downloaded: AtomicBool,
    /// Files still being written when it handed off.
    pending: Mutex<Option<Vec<PathBuf>>>,
    /// The card of the task that began that download waits for it.
    card_waits: AtomicBool,
    /// The task ended while the download went on.
    finished: AtomicBool,
    /// The file waited for is the current task's (none has begun since).
    ours: AtomicBool,
    /// That download's end was said in place of the current task's.
    end_told: AtomicBool,
}

impl TaskFiles {
    /// Follow a background task's event.
    pub fn note(&self, event: &AgentEvent) {
        match event {
            AgentEvent::Started { .. } => {
                self.downloaded.store(false, Ordering::SeqCst);
                // A new task runs on the back desk: not ended.
                self.finished.store(false, Ordering::SeqCst);
                self.ours.store(false, Ordering::SeqCst);
                self.end_told.store(false, Ordering::SeqCst);
            }
            AgentEvent::Executed { action, .. } if downloads_something(action) => {
                self.downloaded.store(true, Ordering::SeqCst);
            }
            _ => {}
        }
    }

    /// Whether the task's own steps downloaded or saved something.
    pub fn downloaded(&self) -> bool {
        self.downloaded.load(Ordering::SeqCst)
    }

    /// `files` are still being written: the back desk is kept as it is.
    /// `card_waits`: the task's card comes once they are done.
    pub fn hold(&self, files: Vec<PathBuf>, card_waits: bool) {
        *self.pending.lock().unwrap() = Some(files);
        self.card_waits.store(card_waits, Ordering::SeqCst);
        self.ours.store(true, Ordering::SeqCst);
        self.finished.store(false, Ordering::SeqCst);
    }

    /// The download being waited for is done (or stopped); whether the task
    /// on the back desk (its own, or one begun since) has ended meanwhile.
    pub fn release(&self) -> bool {
        *self.pending.lock().unwrap() = None;
        // Before the card stops waiting: its end is one or the other.
        if self.still_going() {
            self.end_told.store(true, Ordering::SeqCst);
        }
        self.card_waits.store(false, Ordering::SeqCst);
        self.finished.swap(false, Ordering::SeqCst)
    }

    /// The task ended: `true` when a download still goes on (its end lets the
    /// back desk go).
    pub fn task_finished(&self) -> bool {
        let waiting = self.waiting();
        if waiting {
            self.finished.store(true, Ordering::SeqCst);
        }
        waiting
    }

    /// Whether the current task's card waits for its download (not that of a
    /// task before it, whose download goes on).
    pub fn still_going(&self) -> bool {
        self.card_waits.load(Ordering::SeqCst) && self.ours.load(Ordering::SeqCst)
    }

    /// Whether the current task's download ended first and its end is the one
    /// said.
    pub fn end_told(&self) -> bool {
        self.end_told.load(Ordering::SeqCst)
    }

    /// Whether a download is still being waited for: the back desk's browser
    /// is writing it, so it is never closed or restarted.
    pub fn waiting(&self) -> bool {
        self.pending.lock().unwrap().is_some()
    }
}

/// A step that downloads or saves something: a click, key or tool whose own
/// words name a download or a save, a typed command that downloads
/// ([`cc_core::action::command::fetches`]), or a page opened at a file's link.
/// Only ever lets a file be taken as the task's result, never runs anything.
pub fn downloads_something(action: &Action) -> bool {
    let words = [&action.message, &action.say]
        .into_iter()
        .flatten()
        .map(|w| w.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    let named = ["download", "save"].iter().any(|w| words.contains(w));
    match action.action {
        ActionKind::Type => action
            .text
            .as_deref()
            .is_some_and(cc_core::action::command::fetches),
        ActionKind::Tool => {
            let target = action
                .args
                .as_ref()
                .and_then(|a| a["target"].as_str().map(str::to_string));
            named || target.as_deref().is_some_and(is_file_link)
        }
        ActionKind::Click | ActionKind::Key => named,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn only_its_own_download_steps_count() {
        for json in [
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the Download button"}"#,
            r#"{"action":"key","text":"ctrl+s","message":"Save the page"}"#,
            r#"{"action":"type","text":"wget https://download.fedoraproject.org/x.iso"}"#,
            r#"{"action":"tool","name":"open","args":{"target":"https://download.fedoraproject.org/pub/Fedora-41.iso"}}"#,
        ] {
            assert!(downloads_something(&step(json)), "{json}");
        }
        for json in [
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Search"}"#,
            r#"{"action":"type","text":"cheap flights to Rome"}"#,
            r#"{"action":"tool","name":"open","args":{"target":"https://example.com/flights.html"}}"#,
            r#"{"action":"tool","name":"open","args":{"target":"https://example.com/flights"}}"#,
        ] {
            assert!(!downloads_something(&step(json)), "{json}");
        }
    }

    #[test]
    fn a_new_task_starts_with_nothing_downloaded() {
        let t = TaskFiles::default();
        let worker = cc_core::workers::BACKGROUND_BASE;
        t.note(&AgentEvent::Executed {
            worker,
            action: step(r#"{"action":"click","x":0.5,"y":0.5,"message":"Download it"}"#),
        });
        assert!(t.downloaded());
        t.note(&AgentEvent::Started {
            worker,
            prompt: "x".into(),
        });
        assert!(!t.downloaded());
        t.hold(vec![PathBuf::from("/x.crdownload")], true);
        assert!(t.waiting() && t.still_going());
        assert!(t.task_finished(), "the task ends while it waits");
        assert!(t.release(), "its end lets the back desk go");
        assert!(!t.waiting() && !t.still_going());
        assert!(!t.task_finished());
        // A task begun while it waits is not ended by the one before it.
        t.hold(vec![PathBuf::from("/x.crdownload")], false);
        assert!(t.task_finished());
        t.note(&AgentEvent::Started {
            worker,
            prompt: "y".into(),
        });
        assert!(!t.release(), "the new task still runs");
    }
}
