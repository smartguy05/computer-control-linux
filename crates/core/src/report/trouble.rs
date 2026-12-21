//! The trouble detector: notices that the user is having trouble, from what
//! happened (pure; every call takes `now`, so tests use a fake clock).
//!
//! Rules (see `.memories/features/problem-reports/notes.md` for why):
//! - One ordinary failure never leads to an offer. [`Rules::same_kind`] failures
//!   of one kind, or [`Rules::any_kind`] of any kind, within [`Rules::window`]
//!   do; so does a failed stronger-model retry, a crash on the last run, a
//!   complaint ("that didn't work") after a failure, the same request
//!   [`Rules::repeats`] times within [`Rules::repeat_window`], and
//!   [`Rules::not_caught`] "I didn't catch that"s in a row.
//! - A turn the user stopped is not a failure. Background failures count only
//!   once a hand-off says the task failed.
//! - Never while a question is open, a reminder is being delivered or the
//!   retry offer waits for its answer ([`Moment`]): the retry is offered first;
//!   a report only after it failed or was declined.
//! - After a declined offer, nothing for [`Rules::cool_down`]; never more than
//!   [`Rules::max_per_day`] offers (or reports sent or queued) in 24 hours.

use jiff::Timestamp;
use std::time::Duration;

/// The detector's thresholds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    /// How far back failures count (about ten minutes).
    pub window: Duration,
    /// Failures of one kind within `window` that lead to an offer (2).
    pub same_kind: usize,
    /// Failures of any kinds within `window` that lead to an offer (3).
    pub any_kind: usize,
    /// The same request this many times (3)...
    pub repeats: usize,
    /// ...within this long (5 minutes) is trouble.
    pub repeat_window: Duration,
    /// "I didn't catch that" this many times in a row (3).
    pub not_caught: usize,
    /// Quiet after a declined offer (6 hours).
    pub cool_down: Duration,
    /// Most offers, and reports sent or queued, in 24 hours (`report.max_per_day`).
    pub max_per_day: u32,
}

impl Rules {
    /// The defaults above, with `max_per_day`.
    pub fn new(max_per_day: u32) -> Self {
        let _ = max_per_day;
        todo!("problem reports: detector rules")
    }
}

/// What kind of failure a turn ended in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trouble {
    /// It used all its steps.
    StepLimit,
    /// The model failed or gave something unusable.
    Model,
    /// No connection to the model.
    Offline,
    /// A step was refused or blocked (a hidden app).
    Refused,
    /// A background task handed off as failed.
    HandOff,
    /// Anything else (desktop, tool, config).
    Other,
}

impl Trouble {
    /// The kind of failure in an `AgentEvent::Error` message; `None` when the
    /// user stopped the turn (not a failure).
    pub fn of(message: &str) -> Option<Self> {
        let _ = message;
        todo!("problem reports: failure kinds")
    }
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Ok,
    Failed(Trouble),
    /// The user stopped it (Stop): not a failure.
    Cancelled,
}

/// How the stronger-model retry offer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryEnd {
    Declined,
    /// The retry ran and failed too.
    Failed,
    Succeeded,
}

/// Something the detector is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// A turn finished. `request` is what the user asked, in their words.
    Turn {
        request: String,
        ended: Ended,
        /// It ran on the user's screen (background turns never count).
        foreground: bool,
    },
    /// A background task handed off as failed.
    HandOffFailed { request: String },
    /// The stronger-model retry offer ended (its turn is not also a `Turn`).
    Retry(RetryEnd),
    /// The user said or typed this (complaints: "that didn't work").
    Said(String),
    /// Speech was not understood ("I didn't catch that").
    NotCaught,
    /// The previous run crashed.
    Crashed,
}

/// What is going on right now, from the session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Moment {
    /// A spoken question is being asked or listened for (the approval floor).
    pub asking: bool,
    /// A reminder is being delivered.
    pub reminder: bool,
    /// The stronger-model retry offer waits for its answer.
    pub retry_open: bool,
    /// Reports sent or queued in the last 24 hours (the outbox).
    pub reports_today: u32,
}

/// Why a report is offered (or was asked for).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Several failures of different kinds.
    Failures,
    /// The same kind of failure more than once.
    SameFailure(Trouble),
    /// The stronger-model retry failed too.
    RetryFailed,
    /// The last run crashed.
    Crash,
    /// The user said it went wrong after a failure.
    Complaint,
    /// Speech was not understood several times in a row.
    NotUnderstood,
    /// The same request again and again.
    Repeated,
    /// The user asked for a report.
    Asked,
}

impl Reason {
    /// A few words for the issue title and duplicate matching ("keeps failing").
    /// Stable: duplicates are found by it.
    pub fn short(self) -> &'static str {
        todo!("problem reports: short reasons")
    }

    /// A sentence for the report body, in plain words.
    pub fn plain(self) -> String {
        todo!("problem reports: plain reasons")
    }
}

/// An offer to tell the helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub reason: Reason,
    /// The user's requests that went wrong, oldest first (for the report).
    pub evidence: Vec<String>,
}

/// Follows what happens and decides when to offer a report.
#[derive(Debug)]
pub struct Detector {
    #[allow(dead_code)]
    rules: Rules,
}

impl Detector {
    pub fn new(rules: Rules) -> Self {
        Self { rules }
    }

    /// Take note of `signal`, which happened at `now`.
    pub fn observe(&mut self, signal: Signal, now: Timestamp) {
        let _ = (signal, now);
        todo!("problem reports: observe")
    }

    /// An offer, if one is due and `moment` allows it. A returned offer counts
    /// towards the daily cap and its trouble is not offered again.
    pub fn offer(&mut self, now: Timestamp, moment: Moment) -> Option<Offer> {
        let _ = (now, moment);
        todo!("problem reports: offer")
    }

    /// The user said no at `now`: the cool-down starts.
    pub fn declined(&mut self, now: Timestamp) {
        let _ = now;
        todo!("problem reports: declined")
    }

    /// A report was sent or queued at `now` (offered or asked for).
    pub fn reported(&mut self, now: Timestamp) {
        let _ = now;
        todo!("problem reports: reported")
    }
}
