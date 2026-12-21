//! The report itself (pure): a title the helper can scan, labels to filter by,
//! and a Markdown body a developer can read in one screen. Everything in it
//! passes through `memory::guard::redact` (keys, card numbers, ID numbers), and
//! the names of hidden apps are taken out. Only what is listed in [`Facts`] can
//! reach it: never window titles, clipboard text, memory contents, file
//! contents or typed text (beyond the steps' labels).

use super::trouble::Reason;
use crate::config::Config;

/// The longest body sent (GitHub allows 65,536 characters). The log is cut
/// first, then the oldest turns.
pub const MAX_BODY: usize = 60_000;

/// How many of the log's last lines go in.
pub const LOG_LINES: usize = 100;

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
        todo!("problem reports: issue")
    }

    /// The same report with a link to its screenshot (`IssueTracker::attach`),
    /// or a line saying the picture could not be attached (`None`).
    pub fn with_picture(&self, link: Option<&str>) -> Report {
        let _ = link;
        todo!("problem reports: picture link")
    }

    /// The `reporter: <name>` label.
    pub fn reporter_label(&self) -> Option<&str> {
        todo!("problem reports: reporter label")
    }
}

/// The label for `reporter`.
pub fn reporter_label(reporter: &str) -> String {
    let _ = reporter;
    todo!("problem reports: reporter label")
}

/// Build the report from `facts`.
pub fn build(facts: &Facts) -> Report {
    let _ = facts;
    todo!("problem reports: build")
}

/// The settings worth showing the helper: provider, model, voice mode,
/// approvals, screen and action switches. Never a secret (the config holds none).
pub fn flags(cfg: &Config) -> Vec<(String, String)> {
    let _ = cfg;
    todo!("problem reports: flags")
}
