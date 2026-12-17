//! Hand-offs from background tasks: remembered for their card's buttons and for
//! "show me", written to a report page, and opened on the user's screen.

use cc_tools::handoff::{HandOff, report};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Hand-off card ids start here, above the confirmer's ids.
pub const HANDOFF_BASE: u64 = 1 << 40;

/// "Show me" works this long after a hand-off.
const SHOW_ME_FOR: Duration = Duration::from_secs(300);

/// What a hand-off card button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Open(String),
    Report(PathBuf),
    Peek,
    Dismiss,
}

#[derive(Debug, Clone)]
struct Delivered {
    url: Option<String>,
    report: Option<PathBuf>,
    at: Instant,
}

/// The current task (request and start) and the hand-offs not yet dismissed.
#[derive(Default)]
pub struct HandOffs {
    current: Mutex<Option<(String, Instant, bool)>>,
    delivered: Mutex<HashMap<u64, Delivered>>,
    last: Mutex<Option<u64>>,
    next: AtomicU64,
}

/// Buttons for a hand-off card.
pub fn buttons(has_url: bool, has_report: bool) -> Vec<String> {
    let mut b = Vec::new();
    if has_url {
        b.push("show=Show me".to_string());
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

/// A short spoken answer to a waiting approval: `Some(true)` for "yes" / "go
/// ahead" / "send it", `Some(false)` for "no" / "skip" / "not yet". A refusal
/// anywhere wins ("no, don't send it"). Longer sentences are new requests, `None`.
pub fn approval(text: &str) -> Option<bool> {
    const NO: [&str; 7] = ["no", "nope", "nah", "dont", "skip", "cancel", "not"];
    const YES: [&str; 10] = [
        "yes",
        "yeah",
        "yep",
        "yup",
        "sure",
        "ok",
        "okay",
        "approve",
        "approved",
        "absolutely",
    ];
    const YES_PHRASES: [&str; 6] = [
        "go ahead",
        "do it",
        "send it",
        "submit it",
        "please do",
        "go for it",
    ];
    let w = words(text);
    let tokens: Vec<&str> = w.split_whitespace().collect();
    if tokens.is_empty() || tokens.len() > 6 {
        return None;
    }
    if tokens.iter().any(|t| NO.contains(t)) {
        return Some(false);
    }
    let yes = YES.contains(&tokens[0]) || YES_PHRASES.iter().any(|p| w.starts_with(p));
    yes.then_some(true)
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
        let buttons = buttons(h.url.is_some(), report.is_some());
        self.delivered.lock().unwrap().insert(
            id,
            Delivered {
                url: h.url.clone(),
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
            "show" => Choice::Open(d.url?),
            "report" => Choice::Report(d.report?),
            "peek" => Choice::Peek,
            _ => Choice::Dismiss,
        };
        if matches!(choice, Choice::Open(_) | Choice::Dismiss) {
            map.remove(&id);
        }
        Some(choice)
    }

    /// The last hand-off's page, if it came recently ("show me").
    pub fn recent_url(&self) -> Option<(u64, String)> {
        let id = (*self.last.lock().unwrap())?;
        let map = self.delivered.lock().unwrap();
        let d = map.get(&id)?;
        (d.at.elapsed() < SHOW_ME_FOR)
            .then(|| d.url.clone().map(|u| (id, u)))
            .flatten()
    }
}

/// Open `target` (a URL or a file) on the user's own screen and bring it forward.
pub async fn open_here(target: &str) {
    cc_desktop::shell::focus::focus_next().await;
    let _ = tokio::process::Command::new("gio")
        .arg("open")
        .arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await;
}

/// Without the overlay: a desktop notification with the same buttons. Returns
/// the chosen key (`notify-send --wait` prints it).
pub async fn notify(title: &str, summary: &str, buttons: &[String]) -> Option<String> {
    let mut cmd = tokio::process::Command::new("notify-send");
    cmd.arg("--app-name=Juniper").arg("--wait");
    for b in buttons {
        cmd.arg(format!("--action={b}"));
    }
    cmd.arg(title).arg(summary);
    let out = cmd.output().await.ok()?;
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!key.is_empty()).then_some(key)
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
    fn spoken_approvals() {
        for yes in [
            "Yes",
            "yes, send it",
            "Go ahead.",
            "okay do it",
            "sure",
            "submit it please",
        ] {
            assert_eq!(approval(yes), Some(true), "{yes}");
        }
        for no in ["No", "no, don't send it", "skip it", "not yet", "nope"] {
            assert_eq!(approval(no), Some(false), "{no}");
        }
        for other in [
            "",
            "open the Files app",
            "yes and then also email the report to my boss tomorrow",
            "what time is it",
        ] {
            assert_eq!(approval(other), None, "{other}");
        }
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
        assert_eq!(buttons[0], "show=Show me");
        assert!(buttons.contains(&"report=Report".to_string()));
        assert_eq!(
            h.recent_url(),
            Some((id, "https://x.example/f".to_string()))
        );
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
        assert_eq!(h.recent_url(), None);
    }

    #[test]
    fn no_show_button_without_a_page() {
        let dir = tempfile::tempdir().unwrap();
        let h = HandOffs::default();
        let (id, buttons) = h.deliver(&sample(None), dir.path());
        assert!(!buttons.iter().any(|b| b.starts_with("show=")));
        assert_eq!(h.choose(id, "show"), None);
        assert_eq!(h.recent_url(), None);
    }
}
