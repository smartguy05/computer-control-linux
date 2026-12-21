//! Sending one agreed report, or queueing it, and what the user hears after:
//! "Okay, I've told Anthony.", "I couldn't reach the internet, so I'll send it
//! later." or, when the tracker refuses the token or repository, that reporting
//! is not set up (with a notice for the helper).

use super::ask::{NOT_SET_UP_LINE, QUEUED_LINE, sent_line};
use super::setup_problem;
use crate::Parts;
use cc_core::CoreError;
use cc_core::config::Config;
use cc_core::report::{Flushed, Outbox, Report, Which, deliver, flush};
use cc_core::traits::{IssueTracker, SendFailure};
use jiff::Timestamp;
use std::sync::Arc;

/// Said when a report was refused for another reason (it is dropped).
pub const NOT_SENT_LINE: &str = "Sorry, I couldn't send it.";

/// For the helper, when a queued report waited a week and was given up.
pub const GAVE_UP_NOTICE: &str = "Problem reports: a report could not be sent for a week (no \
     internet, or GitHub could not be reached) and was given up. Check this computer's connection \
     (docs/REPORTS.md).";

/// For the helper, when the tracker refuses the token or repository.
pub const NOT_SET_UP_NOTICE: &str = "Problem reports: GitHub refused the token or the repository. \
     Check report.repo and the github token (docs/REPORTS.md).";

/// The tracker and the outbox of a reporter that is set up.
pub(crate) struct Sender {
    pub tracker: Arc<dyn IssueTracker>,
    pub outbox: Outbox,
}

/// How sending went, for the lines after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    Delivered,
    Queued,
    NotSetUp,
    Dropped,
}

impl Sent {
    /// What the user hears.
    pub fn line(self, helper: &str) -> String {
        match self {
            Self::Delivered => sent_line(helper),
            Self::Queued => QUEUED_LINE.to_string(),
            Self::NotSetUp => NOT_SET_UP_LINE.to_string(),
            Self::Dropped => NOT_SENT_LINE.to_string(),
        }
    }
}

impl Sender {
    /// Send `report` (with `picture`) now, or queue it if the tracker cannot
    /// be reached. Only the redacted report is ever kept.
    pub async fn send(&self, report: &Report, picture: Option<&[u8]>) -> Sent {
        let now = Timestamp::now();
        let id = format!("r{}", now.as_millisecond());
        match deliver(self.tracker.as_ref(), report, &id, picture, now).await {
            Ok(done) => {
                tracing::info!("problem report sent: {done:?}");
                if let Err(e) = self.outbox.record_sent(now) {
                    tracing::warn!("problem reports: {e}");
                }
                Sent::Delivered
            }
            Err(CoreError::Tracker(why, msg)) if why.retry() => {
                tracing::warn!("problem report queued: {msg}");
                match self.outbox.push(report, picture, now) {
                    Ok(_) => Sent::Queued,
                    Err(e) => {
                        tracing::warn!("problem report could not be queued: {e}");
                        Sent::Dropped
                    }
                }
            }
            Err(CoreError::Tracker(SendFailure::NotSetUp, msg)) => {
                tracing::warn!("problem reports are not set up: {msg}");
                Sent::NotSetUp
            }
            Err(e) => {
                tracing::warn!("problem report refused: {e}");
                Sent::Dropped
            }
        }
    }

    /// Send what waits in the outbox (`which`), after giving up what waited
    /// a week.
    pub async fn flush(&self, which: Which) -> Flushed {
        if self.outbox.pending().is_empty() {
            return Flushed::default();
        }
        let done = flush(&self.outbox, self.tracker.as_ref(), Timestamp::now(), which).await;
        if !done.sent.is_empty() {
            tracing::info!("sent {} queued problem report(s)", done.sent.len());
        }
        done
    }

    /// Reports sent, or queued, in the last day.
    pub fn today(&self) -> u32 {
        self.outbox.today(Timestamp::now())
    }

    /// Reports actually sent in the last day.
    pub fn sent_today(&self) -> u32 {
        self.outbox.sent_today(Timestamp::now())
    }

    /// Reports queued in the last day and still waiting.
    pub fn queued_today(&self) -> u32 {
        self.outbox.queued_today(Timestamp::now())
    }
}

/// The GitHub tracker and the outbox in the data folder, or why there is none.
pub(crate) fn from_config(cfg: &Config, parts: &Parts) -> (Option<Sender>, Option<String>) {
    let token = parts
        .secrets
        .named("github")
        .filter(|t| !t.trim().is_empty());
    if let Some(problem) = setup_problem(cfg, token.is_some()) {
        return (None, Some(problem));
    }
    let r = &cfg.report;
    let tracker =
        cc_providers::github::GitHub::new(token.unwrap_or_default(), &r.repo, &r.files_repo, None);
    let dir = cc_core::config::data_dir().map(|d| d.join("reports"));
    match (tracker, dir) {
        (Ok(t), Ok(dir)) => (
            Some(Sender {
                tracker: Arc::new(t),
                outbox: Outbox::open(&dir),
            }),
            None,
        ),
        (Err(e), _) | (_, Err(e)) => (None, Some(format!("Problem reports: {e}"))),
    }
}
