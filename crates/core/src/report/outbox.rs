//! Reports waiting to be sent, and the count of reports sent, in a private
//! data file (`StoreFile`, JSON). Only the redacted [`Report`] is kept; its
//! screenshot is a file next to it with private permissions. Retried on start
//! (everything) and now and then (what is due), oldest first, backing off: 15
//! minutes after the first failure, then hourly, then every 6 hours once it
//! has waited a day. A report is given up when it has waited [`MAX_AGE`] and
//! one more try after that failed and waited its turn (the caller tells the
//! helper); being offline overnight loses nothing. The clock may be changed:
//! times ahead of now are put back to now (a queued report's age starts
//! again; a retry is never further off than the slowest back-off), so a clock
//! that was wrong never fills the daily count, and a jump ahead never drops a
//! report at once. A
//! report the tracker will never take (bad token, no such repository) is
//! dropped at once and the user is told once that reporting is not set up.

use super::build::Report;
use super::deliver::{Delivered, deliver};
use super::trouble::Remembered;
use crate::error::{CoreError, Result};
use crate::store_file::{Format, StoreFile, write_private};
use crate::traits::{IssueTracker, SendFailure};
use jiff::Timestamp;
use std::path::{Path, PathBuf};

/// How long a report waits before it is given up.
pub const MAX_AGE: jiff::SignedDuration = jiff::SignedDuration::from_hours(7 * 24);

/// The first retry, after the try when it was agreed (set when queued).
const FIRST_RETRY: jiff::SignedDuration = jiff::SignedDuration::from_mins(15);
/// Retries in its first day.
const HOURLY: jiff::SignedDuration = jiff::SignedDuration::from_hours(1);
/// Retries after that.
const SLOW: jiff::SignedDuration = jiff::SignedDuration::from_hours(6);
/// Times this far ahead of now are two clocks a little apart, not a change.
pub(super) const SLACK: jiff::SignedDuration = jiff::SignedDuration::from_mins(5);

/// Which queued reports a [`flush`] tries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// Those whose next try is due (the regular flush).
    Due,
    /// All of them (at start: the network may be back).
    All,
}

/// One report waiting to be sent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Queued {
    pub id: String,
    pub report: Report,
    /// Its screenshot, a file next to the queue.
    pub picture: Option<PathBuf>,
    pub tries: u32,
    pub queued: Timestamp,
    /// When it is tried next (`None`: whenever).
    #[serde(default)]
    pub next: Option<Timestamp>,
    /// A try failed after it had waited [`MAX_AGE`].
    #[serde(default)]
    pub late: bool,
}

/// What became of a report that failed to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// It stays queued.
    Retry,
    /// Refused: dropped.
    GaveUp,
    /// The tracker refuses the token or repository: dropped; reporting is not set up.
    NotSetUp,
}

/// What a [`flush`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flushed {
    pub sent: Vec<Delivered>,
    /// Some report was refused because reporting is not set up.
    pub not_set_up: bool,
    /// Reports given up after waiting [`MAX_AGE`].
    pub given_up: usize,
}

/// What `outbox.json` holds.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Book {
    /// Oldest first.
    queued: Vec<Queued>,
    /// When reports were sent, for the daily count (only the last day is kept).
    sent: Vec<Timestamp>,
    /// The trouble detector's cool-down and offers.
    detector: Remembered,
}

const DAY: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

/// The queue in `dir` (`outbox.json` and its pictures).
pub struct Outbox {
    dir: PathBuf,
    file: StoreFile<Book>,
}

impl Outbox {
    /// The outbox in `dir` (created when first written).
    pub fn open(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
            file: StoreFile::new(dir.join("outbox.json"), Format::Json),
        }
    }

    /// Queue `report` (and its JPEG) at `now`; its id.
    pub fn push(&self, report: &Report, picture: Option<&[u8]>, now: Timestamp) -> Result<String> {
        let taken: Vec<String> = self.file.get().queued.into_iter().map(|q| q.id).collect();
        let base = format!("r{}", now.as_millisecond());
        let id = (0..)
            .map(|n| {
                if n == 0 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                }
            })
            .find(|id| !taken.contains(id))
            .unwrap_or(base);
        let picture = match picture {
            Some(jpeg) => {
                let path = self.dir.join(format!("{id}.jpg"));
                write_private(&path, jpeg)?;
                Some(path)
            }
            None => None,
        };
        let queued = Queued {
            id: id.clone(),
            report: report.clone(),
            picture,
            tries: 0,
            queued: now,
            // It was just tried (and failed) when it was agreed.
            next: Some(now + FIRST_RETRY),
            late: false,
        };
        self.file.update(|b| b.queued.push(queued))?;
        Ok(id)
    }

    /// What waits, oldest first.
    pub fn pending(&self) -> Vec<Queued> {
        let mut q = self.file.get().queued;
        q.sort_by_key(|q| q.queued);
        q
    }

    /// Report `id` was sent at `now`: it and its picture are removed.
    pub fn done(&self, id: &str, now: Timestamp) -> Result<()> {
        self.remove(id)?;
        self.record_sent(now)
    }

    /// A report sent straight away (never queued), for the daily count.
    pub fn record_sent(&self, now: Timestamp) -> Result<()> {
        self.file.update(|b| {
            b.sent.retain(|t| within_day(*t, now));
            b.sent.push(now);
        })
    }

    /// What the trouble detector kept here.
    pub fn remembered(&self) -> Remembered {
        self.file.get().detector
    }

    /// Keep `kept` for the trouble detector's next run.
    pub fn remember(&self, kept: &Remembered) -> Result<()> {
        if self.file.get().detector == *kept {
            return Ok(());
        }
        self.file.update(|b| b.detector = kept.clone())
    }

    /// Report `id` failed to send at `now` because of `why`. A report that
    /// may go later stays, however often it failed ([`Outbox::give_up_old`]
    /// ends it by age), and its next try backs off.
    pub fn failed(&self, id: &str, why: SendFailure, now: Timestamp) -> Result<Kept> {
        if !why.retry() {
            self.remove(id)?;
            return Ok(match why {
                SendFailure::NotSetUp => Kept::NotSetUp,
                _ => Kept::GaveUp,
            });
        }
        self.file.update(|b| {
            if let Some(q) = b.queued.iter_mut().find(|q| q.id == id) {
                q.tries += 1;
                q.late |= now - q.queued >= MAX_AGE;
                // The first retry was set when it was queued.
                let wait = if now - q.queued < DAY { HOURLY } else { SLOW };
                q.next = Some(now + wait);
            }
        })?;
        Ok(Kept::Retry)
    }

    /// Take out (with their pictures) the reports that have waited
    /// [`MAX_AGE`] at `now`, and failed a try after that whose next try is
    /// due, and return them.
    pub fn give_up_old(&self, now: Timestamp) -> Vec<Queued> {
        self.after_clock_change(now);
        let old: Vec<Queued> = self
            .pending()
            .into_iter()
            .filter(|q| now - q.queued >= MAX_AGE && q.late && q.next.is_none_or(|t| t <= now))
            .collect();
        for q in &old {
            if let Err(e) = self.remove(&q.id) {
                tracing::warn!("outbox: {e}");
            }
        }
        old
    }

    /// Times ahead of `now` (the clock was put back) made `now`: a queued
    /// report waits [`MAX_AGE`] from now, and is tried at the next flush when
    /// its next try is further off than [`SLOW`]; sends ahead are forgotten.
    fn after_clock_change(&self, now: Timestamp) {
        let b = self.file.get();
        let ahead = |t: Timestamp| t > now + SLACK;
        let changed = b.sent.iter().any(|t| ahead(*t))
            || b.queued
                .iter()
                .any(|q| ahead(q.queued) || q.next.is_some_and(|t| t > now + SLOW));
        if !changed {
            return;
        }
        tracing::info!("outbox: the clock was put back; times ahead of now are now");
        let updated = self.file.update(|b| {
            b.sent.retain(|t| !ahead(*t));
            for q in &mut b.queued {
                if ahead(q.queued) {
                    q.queued = now;
                    q.late = false;
                }
                if q.next.is_some_and(|t| t > now + SLOW) {
                    q.next = Some(now);
                }
            }
        });
        if let Err(e) = updated {
            tracing::warn!("outbox: {e}");
        }
    }

    /// Reports sent in the 24 hours before `now`, plus those queued in them
    /// (the daily cap counts both).
    pub fn today(&self, now: Timestamp) -> u32 {
        let b = self.file.get();
        count(Self::sent_in(&b, now) + Self::queued_in(&b, now))
    }

    /// Reports actually sent in the 24 hours before `now`.
    pub fn sent_today(&self, now: Timestamp) -> u32 {
        count(Self::sent_in(&self.file.get(), now))
    }

    /// Reports queued in the 24 hours before `now` and still waiting.
    pub fn queued_today(&self, now: Timestamp) -> u32 {
        count(Self::queued_in(&self.file.get(), now))
    }

    fn sent_in(b: &Book, now: Timestamp) -> usize {
        b.sent.iter().filter(|t| within_day(**t, now)).count()
    }

    fn queued_in(b: &Book, now: Timestamp) -> usize {
        b.queued
            .iter()
            .filter(|q| within_day(q.queued, now))
            .count()
    }

    /// Take report `id` and its picture out of the queue.
    fn remove(&self, id: &str) -> Result<()> {
        let gone = self.file.update(|b| {
            let at = b.queued.iter().position(|q| q.id == id)?;
            Some(b.queued.remove(at))
        })?;
        if let Some(path) = gone.and_then(|q| q.picture) {
            let _ = std::fs::remove_file(path);
        }
        Ok(())
    }
}

/// Whether `t` is in the 24 hours before `now` (and not ahead of it: a clock
/// that was wrong).
pub(super) fn within_day(t: Timestamp, now: Timestamp) -> bool {
    t > now - DAY && t <= now + SLACK
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Try to send what is queued (`which`), oldest first, through `tracker`,
/// after giving up what has waited [`MAX_AGE`]. Stops at the first report
/// that should be retried later (the others would fail too).
pub async fn flush(
    outbox: &Outbox,
    tracker: &dyn IssueTracker,
    now: Timestamp,
    which: Which,
) -> Flushed {
    let mut out = Flushed::default();
    for q in outbox.give_up_old(now) {
        tracing::warn!(
            "a problem report queued at {} could not be sent in {} days and was given up",
            q.queued,
            MAX_AGE.as_hours() / 24
        );
        out.given_up += 1;
    }
    for q in outbox.pending() {
        if which == Which::Due && q.next.is_some_and(|t| t > now) {
            continue;
        }
        let picture = q.picture.as_deref().and_then(|p| std::fs::read(p).ok());
        let why = match deliver(tracker, &q.report, &q.id, picture.as_deref(), now).await {
            Ok(sent) => {
                if let Err(e) = outbox.done(&q.id, now) {
                    tracing::warn!("outbox: {e}");
                }
                out.sent.push(sent);
                continue;
            }
            Err(CoreError::Tracker(why, msg)) => {
                tracing::warn!("a queued report could not be sent: {msg}");
                why
            }
            Err(e) => {
                tracing::warn!("a queued report could not be sent: {e}");
                SendFailure::Unreachable
            }
        };
        match outbox.failed(&q.id, why, now) {
            Ok(Kept::NotSetUp) => out.not_set_up = true,
            Ok(Kept::GaveUp) if !why.retry() => {}
            Ok(_) => break,
            Err(e) => {
                tracing::warn!("outbox: {e}");
                break;
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "outbox_tests.rs"]
mod tests;
