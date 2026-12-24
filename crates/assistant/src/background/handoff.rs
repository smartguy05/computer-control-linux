//! Hand-offs from background tasks: remembered for their card's buttons and for
//! "show me", written to a report page, and shown on the user's screen.
//!
//! "Show me" shows the task's RESULT (B2, the owner: "it opened a tab when I
//! expected it to open the folder where it downloaded it"): a file the task
//! downloaded or made is shown in its folder (never opened or run), else its
//! page is opened. The button says which ("Show the file", "Open the page"),
//! and the spoken end says where the file is ([`super::ending::end_line`]).

use cc_core::traits::AppLauncher;
use cc_tools::handoff::{HandOff, report};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// Hand-off card ids start here, above the confirmer's ids.
pub const HANDOFF_BASE: u64 = 1 << 40;

/// "Show me" works this long after a hand-off.
const SHOW_ME_FOR: Duration = Duration::from_secs(300);

/// What a hand-off card button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Open(String),
    /// Show this file in its folder.
    ShowFile(PathBuf),
    Report(PathBuf),
    Peek,
    Dismiss,
}

#[derive(Debug, Clone)]
struct Delivered {
    url: Option<String>,
    file: Option<PathBuf>,
    report: Option<PathBuf>,
    at: Instant,
}

/// A background task, for its report: also when its card comes after the next
/// task began (its download took that long).
#[derive(Debug, Clone)]
pub struct Task {
    number: u64,
    request: String,
    began: Instant,
}

/// The task running now.
#[derive(Debug)]
struct Current {
    task: Task,
    handed_off: bool,
    /// The file it handed off.
    file: Option<PathBuf>,
}

/// The current task and the hand-offs not yet dismissed.
#[derive(Default)]
pub struct HandOffs {
    current: Mutex<Option<Current>>,
    /// When the current task began, by the clock files are stamped with.
    began: Mutex<Option<SystemTime>>,
    delivered: Mutex<HashMap<u64, Delivered>>,
    last: Mutex<Option<u64>>,
    next: AtomicU64,
}

/// Buttons for a hand-off card: "show" says what it will show.
/// With a file, its page stays one button away ("open").
pub fn buttons(has_file: bool, has_url: bool, has_report: bool) -> Vec<String> {
    let mut b = Vec::new();
    if has_file {
        b.push("show=Show the file".to_string());
        if has_url {
            b.push("open=Open the page".to_string());
        }
    } else if has_url {
        b.push("show=Open the page".to_string());
    }
    if has_report {
        b.push("report=Report".to_string());
    }
    b.push("peek=Peek".to_string());
    b.push("dismiss=Dismiss".to_string());
    b
}

fn words(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Show me", "open it", "let me see", the card's own "show the file" and
/// "open the page", "open the folder", "where is it": show the last
/// hand-off's result (its file in its folder, else its page).
pub fn is_show_me(text: &str) -> bool {
    matches!(
        words(text).as_str(),
        "show me"
            | "show me it"
            | "show it"
            | "show it to me"
            | "show me the page"
            | "show the page"
            | "show the file"
            | "show me the file"
            | "show the folder"
            | "show me the folder"
            | "open the folder"
            | "open the file"
            | "show me where it is"
            | "where is it"
            | "where is the file"
            | "open it"
            | "open the page"
            | "let me see"
            | "let me see it"
            | "yes show me"
            | "ok show me"
            | "okay show me"
    )
}

/// "Open the page", "show me the page": its page, even when it made a file.
pub fn wants_page(text: &str) -> bool {
    matches!(
        words(text).as_str(),
        "open the page" | "show me the page" | "show the page"
    )
}

/// "Stop the background task" and similar.
pub fn is_stop_background(text: &str) -> bool {
    let w = words(text);
    (w.starts_with("stop") || w.starts_with("cancel"))
        && (w.contains("background task") || w.ends_with("background"))
}

impl HandOffs {
    /// A background task started.
    pub fn begin(&self, request: &str) {
        *self.current.lock().unwrap() = Some(Current {
            task: Task {
                number: self.next.fetch_add(1, Ordering::SeqCst),
                request: request.to_string(),
                began: Instant::now(),
            },
            handed_off: false,
            file: None,
        });
        *self.began.lock().unwrap() = Some(SystemTime::now());
    }

    /// When the current task began (its downloads are newer).
    pub fn began(&self) -> Option<SystemTime> {
        *self.began.lock().unwrap()
    }

    /// The current task.
    pub fn task(&self) -> Option<Task> {
        let current = self.current.lock().unwrap();
        current.as_ref().map(|c| c.task.clone())
    }

    /// The current task has handed off, though its card comes later (its
    /// download is still being written).
    pub fn handed_off_later(&self) {
        if let Some(c) = self.current.lock().unwrap().as_mut() {
            c.handed_off = true;
        }
    }

    /// Whether the current task has handed off already.
    pub fn handed_off(&self) -> bool {
        self.current
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|c| c.handed_off)
    }

    /// Record `task`'s `h`, write its report under `output_dir` and return the
    /// card's id and buttons. A task begun since has not handed off by it.
    pub fn deliver_for(
        &self,
        task: Option<&Task>,
        h: &HandOff,
        output_dir: &Path,
    ) -> (u64, Vec<String>) {
        if let Some(c) = self.current.lock().unwrap().as_mut()
            && task.is_some_and(|t| t.number == c.task.number)
        {
            c.handed_off = true;
            c.file = h.file.clone();
        }
        let (request, seconds) = task.map_or((String::new(), 0), |t| {
            (t.request.clone(), t.began.elapsed().as_secs())
        });
        let report = report::write(output_dir, &request, h, seconds)
            .map_err(|e| tracing::warn!("could not write the report: {e}"))
            .ok();
        let id = HANDOFF_BASE + self.next.fetch_add(1, Ordering::SeqCst);
        let buttons = buttons(h.file.is_some(), h.url.is_some(), report.is_some());
        self.delivered.lock().unwrap().insert(
            id,
            Delivered {
                url: h.url.clone(),
                file: h.file.clone(),
                report,
                at: Instant::now(),
            },
        );
        *self.last.lock().unwrap() = Some(id);
        (id, buttons)
    }

    /// What pressing `button` on card `id` does. Showing or dismissing a card is
    /// its last use.
    pub fn choose(&self, id: u64, button: &str) -> Option<Choice> {
        let mut map = self.delivered.lock().unwrap();
        let d = map.get(&id)?.clone();
        let choice = match button {
            // The result: the file it made, else its page.
            "show" => match d.file {
                Some(f) => Choice::ShowFile(f),
                None => Choice::Open(d.url?),
            },
            "open" => Choice::Open(d.url?),
            "report" => Choice::Report(d.report?),
            "peek" => Choice::Peek,
            _ => Choice::Dismiss,
        };
        if matches!(
            choice,
            Choice::Open(_) | Choice::ShowFile(_) | Choice::Dismiss
        ) {
            map.remove(&id);
        }
        Some(choice)
    }

    /// The last hand-off, if it came recently and has something to show
    /// ("show me": its file or its page).
    pub fn recent(&self) -> Option<u64> {
        let id = (*self.last.lock().unwrap())?;
        let map = self.delivered.lock().unwrap();
        let d = map.get(&id)?;
        (d.at.elapsed() < SHOW_ME_FOR && (d.file.is_some() || d.url.is_some())).then_some(id)
    }

    /// Whether hand-off `id` has a page.
    pub fn has_page(&self, id: u64) -> bool {
        self.delivered
            .lock()
            .unwrap()
            .get(&id)
            .is_some_and(|d| d.url.is_some())
    }

    /// The file the current task handed off, if any.
    pub fn own_file(&self) -> Option<PathBuf> {
        self.current.lock().unwrap().as_ref()?.file.clone()
    }
}

/// Open `target` (a URL or a file) on the user's own screen with its default
/// app, and bring it forward.
pub async fn open_here(launcher: &dyn AppLauncher, target: &Path) {
    launcher.focus_next().await;
    if let Err(e) = launcher.open(target).await {
        tracing::debug!("{e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(url: Option<&str>) -> HandOff {
        HandOff {
            summary: "Cheapest is $212.".into(),
            title: "Flights".into(),
            url: url.map(str::to_string),
            ..HandOff::default()
        }
    }

    fn deliver(all: &HandOffs, h: &HandOff, dir: &Path) -> (u64, Vec<String>) {
        all.deliver_for(all.task().as_ref(), h, dir)
    }

    #[test]
    fn recognises_show_me_and_stop() {
        assert!(is_show_me("Show me."));
        assert!(is_show_me("okay, show me"));
        assert!(is_show_me("open it"));
        assert!(!is_show_me("show me the weather in Paris"));
        // The card's own label, and what he expects of a file.
        for said in [
            "Show the file",
            "show me the file",
            "open the folder",
            "show me the folder",
            "show me where it is",
            "where is it",
            "open the page",
        ] {
            assert!(is_show_me(said), "{said}");
        }
        assert!(wants_page("Open the page.") && !wants_page("show me the file"));
        assert!(is_stop_background("Stop the background task"));
        assert!(is_stop_background("cancel the background task please"));
        assert!(!is_stop_background("stop the music"));
    }

    #[test]
    fn delivers_writes_a_report_and_answers_buttons() {
        let dir = tempfile::tempdir().unwrap();
        let h = HandOffs::default();
        h.begin("find flights");
        assert!(!h.handed_off());
        let (id, buttons) = deliver(&h, &sample(Some("https://x.example/f")), dir.path());
        assert!(h.handed_off());
        assert!(id >= HANDOFF_BASE);
        assert_eq!(buttons[0], "show=Open the page", "says what it shows");
        assert!(buttons.contains(&"report=Report".to_string()));
        assert_eq!(h.recent(), Some(id));
        match h.choose(id, "report") {
            Some(Choice::Report(p)) => {
                assert!(std::fs::read_to_string(p).unwrap().contains("find flights"))
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(h.choose(id, "peek"), Some(Choice::Peek));
        assert_eq!(
            h.choose(id, "show"),
            Some(Choice::Open("https://x.example/f".into()))
        );
        assert_eq!(h.choose(id, "show"), None, "gone after showing");
        assert_eq!(h.recent(), None);
    }

    #[test]
    fn show_me_shows_the_file_it_made_before_its_page() {
        let dir = tempfile::tempdir().unwrap();
        let h = HandOffs::default();
        h.begin("download the latest fedora iso");
        let file = dir.path().join("fedora.iso");
        let handoff = HandOff {
            file: Some(file.clone()),
            ..sample(Some("https://fedoraproject.org/workstation/download"))
        };
        let (id, buttons) = deliver(&h, &handoff, dir.path());
        assert_eq!(buttons[0], "show=Show the file");
        // The page stays one button away.
        assert_eq!(buttons[1], "open=Open the page");
        assert_eq!(
            h.choose(id, "open"),
            Some(Choice::Open(
                "https://fedoraproject.org/workstation/download".into()
            ))
        );
        let (id, _) = deliver(&h, &handoff, dir.path());
        assert_eq!(h.recent(), Some(id));
        assert_eq!(h.own_file(), Some(file.clone()));
        assert_eq!(h.choose(id, "show"), Some(Choice::ShowFile(file)));
    }

    /// The card of a task whose download went on comes while the next task
    /// runs: that one has not handed off, and has no file.
    #[test]
    fn a_late_hand_off_is_its_own_tasks() {
        let dir = tempfile::tempdir().unwrap();
        let h = HandOffs::default();
        h.begin("download the latest fedora iso");
        let first = h.task();
        h.begin("look up the ferry times");
        let late = HandOff {
            file: Some(dir.path().join("fedora.iso")),
            ..sample(None)
        };
        let (id, _) = h.deliver_for(first.as_ref(), &late, dir.path());
        assert!(!h.handed_off());
        assert_eq!(h.own_file(), None);
        match h.choose(id, "report") {
            Some(Choice::Report(p)) => {
                assert!(std::fs::read_to_string(p).unwrap().contains("fedora iso"))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn no_show_button_without_a_page() {
        let dir = tempfile::tempdir().unwrap();
        let h = HandOffs::default();
        let (id, buttons) = deliver(&h, &sample(None), dir.path());
        assert!(!buttons.iter().any(|b| b.starts_with("show=")));
        assert_eq!(h.choose(id, "show"), None);
        assert_eq!(h.recent(), None);
    }
}
