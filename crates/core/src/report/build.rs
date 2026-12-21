//! The report itself (pure): a title the helper can scan, labels to filter by,
//! and a Markdown body a developer can read in one screen. Everything in it
//! passes through `memory::guard::redact` (keys, card numbers, ID numbers), and
//! the names of hidden apps are taken out. Only what is listed in [`Facts`] can
//! reach it: never window titles, clipboard text, memory contents, file
//! contents or typed text (beyond the steps' labels). File paths keep only
//! `~` and their extension, web addresses their host (`paths.rs`).

use super::paths::open_target;
use super::reason::shareable;
use super::scrub::{clean, cut, names_hidden};
use super::trouble::Reason;
use crate::config::Config;
use serde::Serialize;

/// The longest body sent (GitHub allows 65,536 characters). The log is cut
/// first, then the oldest turns.
pub const MAX_BODY: usize = 60_000;

/// How many of the log's last lines go in.
pub const LOG_LINES: usize = 100;

/// Room kept free in the body for a picture link.
const SPARE: usize = 1_000;

/// The longest title (GitHub allows 256; this one is read at a glance).
const MAX_TITLE: usize = 100;

/// The most characters of the user's words per turn, of steps and their
/// labels, and of a log line.
const MAX_SAID: usize = 300;
const MAX_STEPS: usize = 20;
const MAX_STEP: usize = 120;
const MAX_LOG_LINE: usize = 400;

/// The label every report carries.
pub const AUTO_LABEL: &str = "auto-report";

/// One recent turn, as the report shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnFacts {
    /// What the user asked, in their own words (`TurnLog`).
    pub said: String,
    /// It ended with an answer.
    pub ok: bool,
    /// The history's failure summary ("(Couldn't finish: …) Last steps: …"),
    /// for a turn that failed. Only its first part is used: the steps' JSON can
    /// hold coordinates and typed text.
    pub failure: Option<String>,
    /// The steps' labels (`TurnLog`: "click Send", "type the text").
    pub steps: Vec<String>,
}

/// Everything a report may contain.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    /// `report.reporter` (the machine name when empty).
    pub reporter: String,
    /// `report.reporter_email` (left out when empty).
    pub email: String,
    pub machine: String,
    /// `cc_core::app::name()`.
    pub app: String,
    /// The binary's version (`CARGO_PKG_VERSION` of the binary).
    pub version: String,
    /// `std::env::consts::OS` and anything known about its version.
    pub os: String,
    /// When, with the time zone.
    pub time: jiff::ZonedDateTime,
    pub reason: Reason,
    /// What the helper typed for `<app> report "<what happened>"` (empty otherwise).
    pub note: String,
    /// The last few turns, oldest first.
    pub turns: Vec<TurnFacts>,
    pub provider: String,
    pub model: String,
    /// Settings that help the helper (from [`flags`]; never secrets).
    pub flags: Vec<(String, String)>,
    /// The log's last lines; `None` when no log file is known.
    pub log: Option<Vec<String>>,
    /// Names of hidden apps (from the privacy policy): never in the report.
    pub hidden: Vec<String>,
}

/// A finished, redacted report.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    /// `[<reporter>] <short reason>: <first words of the request>`.
    pub title: String,
    pub body: String,
    /// `reporter: <name>`, [`AUTO_LABEL`], `v<version>`.
    pub labels: Vec<String>,
}

impl Report {
    /// The issue to open for it.
    pub fn issue(&self) -> crate::traits::NewIssue {
        crate::traits::NewIssue {
            title: self.title.clone(),
            body: self.body.clone(),
            labels: self.labels.clone(),
        }
    }

    /// The same report with a link to its screenshot (`IssueTracker::attach`;
    /// stored at `path` in the files repository), or a line saying the
    /// picture could not be attached (`None`). A plain link to the picture's
    /// page, not an image: the page is no image, and a private repository's
    /// raw addresses carry a token. Anything after `?` or `#` is left out.
    pub fn with_picture(&self, link: Option<&str>, path: &str) -> Report {
        let section = match link.map(|l| l.split(['?', '#']).next().unwrap_or_default()) {
            Some(link) => format!(
                "\n\n### Picture of the screen\n\n[Open the picture of the screen]({link}) \
                 (in the files repository at `{path}`)\n"
            ),
            None => {
                "\n\n_The user agreed to a picture of the screen, but it could not be attached._\n"
                    .to_string()
            }
        };
        Report {
            body: format!("{}{section}", self.body.trim_end()),
            ..self.clone()
        }
    }

    /// The `reporter: <name>` label.
    pub fn reporter_label(&self) -> Option<&str> {
        self.labels
            .iter()
            .map(String::as_str)
            .find(|l| l.starts_with(REPORTER_PREFIX))
    }
}

const REPORTER_PREFIX: &str = "reporter: ";

/// The label for `reporter` (GitHub labels hold at most 50 characters).
pub fn reporter_label(reporter: &str) -> String {
    let name: String = reporter
        .trim()
        .chars()
        .take(50 - REPORTER_PREFIX.len())
        .collect();
    format!("{REPORTER_PREFIX}{}", name.trim_end())
}

/// Build the report from `facts`.
pub fn build(facts: &Facts) -> Report {
    let hidden = &facts.hidden;
    let tidy = |t: &str| clean(t.trim(), hidden);
    let reporter = match tidy(&facts.reporter) {
        r if r.is_empty() => tidy(&facts.machine),
        r => r,
    };
    let turns: Vec<TurnFacts> = facts
        .turns
        .iter()
        .map(|t| TurnFacts {
            said: cut(&tidy(&t.said), MAX_SAID),
            ok: t.ok,
            failure: t
                .failure
                .as_deref()
                .map(|f| cut(&tidy(&failure_head(f)), MAX_SAID)),
            steps: t
                .steps
                .iter()
                .take(MAX_STEPS)
                .map(|s| cut(&tidy(&step_label(s)), MAX_STEP))
                .collect(),
        })
        .collect();
    let asked = turns
        .iter()
        .rev()
        .find(|t| !t.ok)
        .or(turns.last())
        .map(|t| t.said.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tidy(&facts.note));
    let head = format!("[{reporter}] {}: ", facts.reason.short());
    let title = if asked.is_empty() {
        head.trim_end().trim_end_matches(':').to_string()
    } else {
        let room = MAX_TITLE.saturating_sub(head.chars().count());
        format!("{head}{}", cut(&asked, room))
    };
    let labels = vec![
        reporter_label(&reporter),
        AUTO_LABEL.to_string(),
        format!("v{}", tidy(&facts.version)),
    ];
    let top = summary(facts, &reporter, &turns, &tidy);
    let log = facts.log.as_ref().map(|lines| {
        lines
            .iter()
            .filter(|l| !names_hidden(l, hidden))
            .map(|l| cut(&tidy(l), MAX_LOG_LINE).replace("```", "'''"))
            .collect::<Vec<_>>()
    });
    Report {
        title,
        body: fit(top, log),
        labels,
    }
}

/// Everything but the log.
fn summary(
    facts: &Facts,
    reporter: &str,
    turns: &[TurnFacts],
    tidy: &dyn Fn(&str) -> String,
) -> String {
    let mut b = format!("## Problem report from {reporter}\n\n");
    let email = tidy(&facts.email);
    let who = if email.is_empty() {
        reporter.to_string()
    } else {
        format!("{reporter} ({email})")
    };
    let rows = [
        ("Reporter", who),
        ("Machine", tidy(&facts.machine)),
        (
            "App",
            format!("{} {}", tidy(&facts.app), tidy(&facts.version)),
        ),
        ("OS", tidy(&facts.os)),
        (
            "Time",
            facts.time.strftime("%Y-%m-%d %H:%M:%S %:z").to_string(),
        ),
        (
            "Model",
            format!("{} / {}", tidy(&facts.provider), tidy(&facts.model)),
        ),
    ];
    b.push_str("| | |\n|---|---|\n");
    for (k, v) in rows {
        b.push_str(&format!("| {k} | {} |\n", v.replace('|', "/")));
    }
    b.push_str(&format!(
        "\n**Why this was sent:** {}\n",
        facts.reason.plain()
    ));
    let note = tidy(&facts.note);
    if !note.is_empty() {
        b.push_str(&format!("\n**Note:** {}\n", cut(&note, MAX_SAID * 2)));
    }
    b.push_str("\n### Last turns (oldest first, in the user's words)\n\n");
    if turns.is_empty() {
        b.push_str("_No turns recorded._\n");
    }
    for (i, t) in turns.iter().enumerate() {
        let outcome = match (&t.failure, t.ok) {
            (_, true) => "finished".to_string(),
            (Some(f), false) => format!("failed: {f}"),
            (None, false) => "failed".to_string(),
        };
        b.push_str(&format!("{}. \"{}\": {outcome}\n", i + 1, t.said));
        if !t.steps.is_empty() {
            b.push_str(&format!("   - Steps: {}\n", t.steps.join("; ")));
        }
    }
    if !facts.flags.is_empty() {
        b.push_str("\n### Settings\n\n");
        for (k, v) in &facts.flags {
            b.push_str(&format!("- `{}` = {}\n", tidy(k), tidy(v)));
        }
    }
    b
}

/// The body: `top`, then as much of the log's tail as fits under the limit.
fn fit(top: String, log: Option<Vec<String>>) -> String {
    let limit = MAX_BODY - SPARE;
    let top = if top.chars().count() > limit / 2 {
        format!("{}\n\n_(The rest was cut to fit.)_\n", cut(&top, limit / 2))
    } else {
        top
    };
    let Some(lines) = log else {
        return format!("{top}\n### Log\n\n_No log file is known for this run._\n");
    };
    let mut start = lines.len().saturating_sub(LOG_LINES);
    loop {
        let shown = &lines[start..];
        let heading = if start == 0 {
            format!("### Log (last {} lines)", shown.len())
        } else {
            format!(
                "### Log (last {} lines; {start} earlier lines cut)",
                shown.len()
            )
        };
        let body = format!("{top}\n{heading}\n\n```text\n{}\n```\n", shown.join("\n"));
        if body.chars().count() <= limit || start == lines.len() {
            return body;
        }
        start += 1;
    }
}

/// A step's label with an `open` target cut to what may be shown: a web
/// address's host, a file's extension ("open *.pdf").
fn step_label(step: &str) -> String {
    match step.strip_prefix("open ") {
        Some(target) => format!("open {}", open_target(target)),
        None => step.to_string(),
    }
}

/// The "(Couldn't finish: …)" head of a failure summary, without the steps'
/// JSON that follows it (coordinates, typed text), and never the model's own
/// words (`reason::shareable`).
fn failure_head(summary: &str) -> String {
    let s = summary.trim();
    let head = match s.find(".)") {
        Some(end) => &s[..end + 2],
        None => s.split(" Last steps:").next().unwrap_or(s),
    };
    let head = head
        .trim_start_matches("(Couldn't finish: ")
        .trim_end_matches(".)")
        .trim_end_matches(')');
    shareable(head)
}

/// The settings worth showing the helper: provider, model, voice mode,
/// approvals, screen and action switches. Never a secret (the config holds
/// none), never the endpoint itself (it may carry a key), never names (the
/// email, hidden apps).
pub fn flags(cfg: &Config) -> Vec<(String, String)> {
    let custom = |s: &str| if s.is_empty() { "default" } else { "custom" };
    let f = [
        ("model.provider", word(&cfg.model.provider)),
        ("model.model", cfg.model.model_id().to_string()),
        ("model.endpoint", custom(&cfg.model.endpoint).to_string()),
        ("voice.mode", word(&cfg.voice.mode)),
        ("voice.tts", word(&cfg.voice.tts)),
        ("voice.wake", cfg.voice.wake.to_string()),
        ("control.confirm", word(&cfg.control.confirm_policy())),
        ("control.approve_by", word(&cfg.control.approve_by)),
        (
            "control.allow_actions",
            cfg.control.allow_actions.to_string(),
        ),
        (
            "control.screen_context",
            cfg.control.screen_context.to_string(),
        ),
        ("control.max_steps", cfg.control.max_steps.to_string()),
        ("memory.learn", cfg.memory.learn.to_string()),
        (
            "privacy.sensitive_apps",
            format!("{} app(s)", cfg.privacy.sensitive_apps.len()),
        ),
    ];
    f.into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (k.to_string(), crate::memory::guard::redact(&v)))
        .collect()
}

/// A config enum as written in the TOML file ("anthropic", "pipeline").
fn word<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}
