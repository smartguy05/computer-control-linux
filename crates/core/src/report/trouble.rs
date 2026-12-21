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
//! - Never while a question is open, a reminder is being delivered, the
//!   retry offer waits for its answer or a foreground turn runs ([`Moment`]):
//!   the retry is offered first; a report only after it failed or was declined.
//! - After a declined offer, nothing for [`Rules::cool_down`]; never more than
//!   [`Rules::max_per_day`] offers (or reports sent or queued) in 24 hours.
//!   Both survive a restart: [`Detector::remembered`] is kept with the outbox
//!   and read back with [`Detector::recalled`].

use super::outbox::within_day;
use super::phrases::{is_complaint, same_request};
pub use super::reason::{Ended, Reason, RetryEnd, Trouble};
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
        Self {
            window: Duration::from_secs(10 * 60),
            same_kind: 2,
            any_kind: 3,
            repeats: 3,
            repeat_window: Duration::from_secs(5 * 60),
            not_caught: 3,
            cool_down: Duration::from_secs(6 * 60 * 60),
            max_per_day,
        }
    }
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
    /// Another question is open: a spoken one being asked or listened for
    /// (the approval floor), a background step waiting for its answer, or a
    /// hand-off that can still be answered.
    pub asking: bool,
    /// A foreground turn is running (its approvals may ask at any moment).
    pub turn: bool,
    /// A reminder is being delivered.
    pub reminder: bool,
    /// The stronger-model retry offer waits for its answer.
    pub retry_open: bool,
    /// Reports sent or queued in the last 24 hours (the outbox).
    pub reports_today: u32,
}

/// An offer to tell the helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub reason: Reason,
    /// The user's requests that went wrong, oldest first (for the report).
    pub evidence: Vec<String>,
}

/// What the detector keeps across a restart: the cool-down after a no, and
/// the offers in the last day that did not become a report.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Remembered {
    pub quiet_until: Option<Timestamp>,
    pub offers: Vec<Timestamp>,
}

/// Follows what happens and decides when to offer a report.
///
/// Failures live in memory only (a restart forgets them); the cool-down and
/// the offers are [`Remembered`], and reports sent or queued are counted by
/// the outbox ([`Moment::reports_today`]).
#[derive(Debug)]
pub struct Detector {
    rules: Rules,
    /// Failures not yet offered or reported: when, what kind, the request.
    failures: Vec<(Timestamp, Trouble, String)>,
    /// Recent foreground requests that ran (for repeats).
    requests: Vec<(Timestamp, String)>,
    /// "I didn't catch that"s in a row.
    not_caught: usize,
    crashed: bool,
    retry_failed: bool,
    complained: bool,
    /// When offers were made that did not become a report (the daily cap;
    /// reports are counted by the outbox).
    offers: Vec<Timestamp>,
    /// The last offer, until it is declined or reported.
    open_offer: Option<Timestamp>,
    quiet_until: Option<Timestamp>,
}

impl Detector {
    pub fn new(rules: Rules) -> Self {
        Self::recalled(rules, Remembered::default())
    }

    /// A detector that goes on from `kept` (after a restart).
    pub fn recalled(rules: Rules, kept: Remembered) -> Self {
        Self {
            rules,
            failures: Vec::new(),
            requests: Vec::new(),
            not_caught: 0,
            crashed: false,
            retry_failed: false,
            complained: false,
            offers: kept.offers,
            open_offer: None,
            quiet_until: kept.quiet_until,
        }
    }

    /// What to keep for the next run.
    pub fn remembered(&self) -> Remembered {
        Remembered {
            quiet_until: self.quiet_until,
            offers: self.offers.clone(),
        }
    }

    /// Take note of `signal`, which happened at `now`.
    pub fn observe(&mut self, signal: Signal, now: Timestamp) {
        match signal {
            Signal::Turn {
                foreground: false, ..
            } => {}
            Signal::Turn { request, ended, .. } => {
                self.not_caught = 0;
                match ended {
                    Ended::Cancelled => {}
                    Ended::Ok => self.requests.push((now, request)),
                    Ended::Failed(kind) => {
                        self.requests.push((now, request.clone()));
                        self.failures.push((now, kind, request));
                    }
                }
            }
            Signal::HandOffFailed { request } => {
                self.failures.push((now, Trouble::HandOff, request));
            }
            Signal::Retry(RetryEnd::Declined) => {}
            Signal::Retry(RetryEnd::Failed) => self.retry_failed = !self.failures.is_empty(),
            Signal::Retry(RetryEnd::Succeeded) => self.failures.clear(),
            Signal::Said(text) => {
                self.not_caught = 0;
                if is_complaint(&text) && !self.recent_failures(now).is_empty() {
                    self.complained = true;
                }
            }
            Signal::NotCaught => self.not_caught += 1,
            Signal::Crashed => self.crashed = true,
        }
    }

    /// An offer, if one is due and `moment` allows it. A returned offer counts
    /// towards the daily cap and its trouble is not offered again.
    pub fn offer(&mut self, now: Timestamp, moment: Moment) -> Option<Offer> {
        if moment.asking || moment.turn || moment.reminder || moment.retry_open {
            return None;
        }
        // A cool-down that ends further off than a whole one is from a clock
        // that was ahead: it is over.
        if self
            .quiet_until
            .is_some_and(|q| q > now + self.rules.cool_down)
        {
            self.quiet_until = None;
        }
        if self.quiet_until.is_some_and(|q| now < q) {
            return None;
        }
        self.offers.retain(|t| within_day(*t, now));
        let used = self.offers.len() as u64 + u64::from(moment.reports_today);
        if used >= u64::from(self.rules.max_per_day) {
            return None;
        }
        let offer = self.due(now)?;
        self.clear();
        self.offers.push(now);
        self.open_offer = Some(now);
        Some(offer)
    }

    /// The user said no at `now`: the cool-down starts.
    pub fn declined(&mut self, now: Timestamp) {
        self.open_offer = None;
        self.clear();
        self.quiet_until = Some(now + self.rules.cool_down);
    }

    /// A report was sent or queued at `now` (offered or asked for). The
    /// outbox counts it from now on, so its offer no longer does.
    pub fn reported(&mut self, now: Timestamp) {
        let _ = now;
        if let Some(t) = self.open_offer.take()
            && let Some(i) = self.offers.iter().rposition(|o| *o == t)
        {
            self.offers.remove(i);
        }
        self.clear();
    }

    /// The user said yes at `now` but nothing was sent or queued (reporting
    /// is not set up, or the report was refused): the offer stays counted.
    pub fn not_sent(&mut self, now: Timestamp) {
        let _ = now;
        self.open_offer = None;
        self.clear();
    }

    /// The trouble worth an offer at `now`, strongest first.
    fn due(&self, now: Timestamp) -> Option<Offer> {
        let recent = self.recent_failures(now);
        let evidence = |list: &[&(Timestamp, Trouble, String)]| -> Vec<String> {
            list.iter().map(|(_, _, r)| r.clone()).collect()
        };
        if self.crashed {
            return Some(Offer {
                reason: Reason::Crash,
                evidence: evidence(&recent),
            });
        }
        if self.retry_failed {
            let all: Vec<_> = self.failures.iter().collect();
            return Some(Offer {
                reason: Reason::RetryFailed,
                evidence: evidence(&all),
            });
        }
        // The latest failure's kind first, then any other kind seen enough.
        let mut kinds: Vec<Trouble> = recent.iter().rev().map(|f| f.1).collect();
        kinds.dedup();
        if let Some(kind) = kinds
            .into_iter()
            .find(|k| recent.iter().filter(|f| f.1 == *k).count() >= self.rules.same_kind)
        {
            let same: Vec<_> = recent.iter().copied().filter(|f| f.1 == kind).collect();
            return Some(Offer {
                reason: Reason::SameFailure(kind),
                evidence: evidence(&same),
            });
        }
        if recent.len() >= self.rules.any_kind {
            return Some(Offer {
                reason: Reason::Failures,
                evidence: evidence(&recent),
            });
        }
        if self.complained {
            return Some(Offer {
                reason: Reason::Complaint,
                evidence: evidence(&recent),
            });
        }
        if let Some(repeated) = self.repeated(now) {
            return Some(Offer {
                reason: Reason::Repeated,
                evidence: vec![repeated],
            });
        }
        if self.not_caught >= self.rules.not_caught {
            return Some(Offer {
                reason: Reason::NotUnderstood,
                evidence: Vec::new(),
            });
        }
        None
    }

    /// Failures within the window before `now`, oldest first.
    fn recent_failures(&self, now: Timestamp) -> Vec<&(Timestamp, Trouble, String)> {
        let since = now - self.rules.window;
        self.failures
            .iter()
            .filter(|(t, _, _)| *t >= since)
            .collect()
    }

    /// The latest request, when it was made [`Rules::repeats`] times within
    /// [`Rules::repeat_window`].
    fn repeated(&self, now: Timestamp) -> Option<String> {
        let since = now - self.rules.repeat_window;
        let (_, last) = self.requests.last()?;
        let times = self
            .requests
            .iter()
            .filter(|(t, r)| *t >= since && same_request(r, last))
            .count();
        (times >= self.rules.repeats).then(|| last.clone())
    }

    /// Forget the trouble seen so far (offered, declined or reported).
    fn clear(&mut self) {
        self.failures.clear();
        self.requests.clear();
        self.not_caught = 0;
        self.crashed = false;
        self.retry_failed = false;
        self.complained = false;
    }
}
