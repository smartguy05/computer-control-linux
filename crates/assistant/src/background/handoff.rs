//! Hand-offs from background tasks: remembered for their card's buttons and for
//! "show me", written to a report page, and shown on the user's screen.
//!
//! "Show me" shows the task's RESULT (B2, the owner: "it opened a tab when I
//! expected it to open the folder where it downloaded it"): a file the task
//! downloaded or made is shown in its folder (never opened or run), else its
//! page is opened. The button says which ("Show the file", "Open the page"),
//! and the spoken end says where the file is ([`end_line`]).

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

/// The current task (request and start) and the hand-offs not yet dismissed.
#[derive(Default)]
pub struct HandOffs {
    current: Mutex<Option<(String, Instant, bool)>>,
    /// When the current task began, by the clock files are stamped with.
    began: Mutex<Option<SystemTime>>,
    delivered: Mutex<HashMap<u64, Delivered>>,
    last: Mutex<Option<u64>>,
    next: AtomicU64,
}

/// Buttons for a hand-off card: "show" says what it will show.
pub fn buttons(has_file: bool, has_url: bool, has_report: bool) -> Vec<String> {
    let mut b = Vec::new();
    if has_file {
        b.push("show=Show the file".to_string());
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

/// "Show me", "open it", "let me see": open the last hand-off's page.
pub fn is_show_me(text: &str) -> bool {
    matches!(
        words(text).as_str(),
        "show me"
            | "show me it"
            | "show it"
            | "show it to me"
            | "show me the page"
            | "open it"
            | "open the page"
            | "let me see"
            | "let me see it"
            | "yes show me"
            | "ok show me"
            | "okay show me"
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
        *self.current.lock().unwrap() = Some((request.to_string(), Instant::now(), false));
        *self.began.lock().unwrap() = Some(SystemTime::now());
    }

    /// When the current task began (its downloads are newer).
    pub fn began(&self) -> Option<SystemTime> {
        *self.began.lock().unwrap()
    }

    /// Whether the current task has handed off already.
    pub fn handed_off(&self) -> bool {
        self.current.lock().unwrap().as_ref().is_some_and(|c| c.2)
    }

    /// Record `h`, write its report under `output_dir` and return the card's id
    /// and buttons.
    pub fn deliver(&self, h: &HandOff, output_dir: &std::path::Path) -> (u64, Vec<String>) {
        let (request, seconds) = {
            let mut cur = self.current.lock().unwrap();
            match cur.as_mut() {
                Some(c) => {
                    c.2 = true;
                    (c.0.clone(), c.1.elapsed().as_secs())
                }
                None => (String::new(), 0),
            }
        };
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

    /// The file of the last hand-off, if it has one.
    pub fn last_file(&self) -> Option<PathBuf> {
        let id = (*self.last.lock().unwrap())?;
        self.delivered.lock().unwrap().get(&id)?.file.clone()
    }
}

/// Most words of a task's summary said when it ends.
pub const END_WORDS: usize = 20;

/// What is said when a background task ends: the first sentence of its
/// summary, at most [`END_WORDS`] words, then where its file is ("It is in
/// your Downloads folder."). One short line: the rest is on its card.
pub fn end_line(summary: &str, file: Option<&Path>, home: Option<&Path>) -> String {
    let first = summary
        .split_inclusive(['.', '!', '?', '\n'])
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("Your background task is done.");
    let words: Vec<&str> = first.split_whitespace().collect();
    let mut line = words[..words.len().min(END_WORDS)].join(" ");
    if words.len() > END_WORDS {
        line = line.trim_end_matches([',', ';', ':']).to_string();
        line.push('…');
    } else if !line.ends_with(['.', '!', '?']) {
        line.push('.');
    }
    if let (Some(f), Some(h)) = (file, home) {
        line.push_str(&format!(
            " It is in {}.",
            cc_tools::handoff::result::folder_words(f, h)
        ));
    }
    line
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

    #[test]
    fn recognises_show_me_and_stop() {
        assert!(is_show_me("Show me."));
        assert!(is_show_me("okay, show me"));
        assert!(is_show_me("open it"));
        assert!(!is_show_me("show me the weather in Paris"));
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
        let (id, buttons) = h.deliver(&sample(Some("https://x.example/f")), dir.path());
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
        let (id, buttons) = h.deliver(&handoff, dir.path());
        assert_eq!(buttons[0], "show=Show the file");
        assert!(!buttons.iter().any(|b| b.contains("Open the page")));
        assert_eq!(h.recent(), Some(id));
        assert_eq!(h.last_file(), Some(file.clone()));
        assert_eq!(h.choose(id, "show"), Some(Choice::ShowFile(file)));
    }

    #[test]
    fn the_end_is_one_short_sentence_and_says_where_the_file_is() {
        let home = tempfile::tempdir().unwrap();
        let downloads = home.path().join("Downloads");
        std::fs::create_dir(&downloads).unwrap();
        let file = downloads.canonicalize().unwrap().join("fedora.iso");
        let long = "I downloaded the Fedora Workstation 41 live image for x86_64 from the official mirror using the browser, which took about four minutes. It is 2.3 GB.";
        let line = end_line(long, Some(&file), Some(home.path()));
        assert!(line.ends_with("It is in your Downloads folder."), "{line}");
        assert!(!line.contains("2.3 GB"), "one sentence: {line}");
        let said = line.split_whitespace().count();
        assert!(said <= END_WORDS + 7, "{said} words: {line}");
        assert_eq!(
            end_line("Cheapest is $212", None, Some(home.path())),
            "Cheapest is $212."
        );
        assert_eq!(end_line("  ", None, None), "Your background task is done.");
    }

    #[test]
    fn no_show_button_without_a_page() {
        let dir = tempfile::tempdir().unwrap();
        let h = HandOffs::default();
        let (id, buttons) = h.deliver(&sample(None), dir.path());
        assert!(!buttons.iter().any(|b| b.starts_with("show=")));
        assert_eq!(h.choose(id, "show"), None);
        assert_eq!(h.recent(), None);
    }
}
