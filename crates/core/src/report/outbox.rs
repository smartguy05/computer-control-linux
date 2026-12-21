//! Reports waiting to be sent, and the count of reports sent, in a private
//! data file (`StoreFile`, JSON). Only the redacted [`Report`] is kept; its
//! screenshot is a file next to it with private permissions. Retried on start
//! and now and then, oldest first, at most [`MAX_TRIES`] times; a report the
//! tracker will never take (bad token, no such repository) is dropped at once
//! and the user is told once that reporting is not set up.

use super::build::Report;
use super::deliver::{Delivered, deliver};
use super::trouble::Remembered;
use crate::error::{CoreError, Result};
use crate::store_file::{Format, StoreFile, write_private};
use crate::traits::{IssueTracker, SendFailure};
use jiff::Timestamp;
use std::path::{Path, PathBuf};

/// Most times one report is tried.
pub const MAX_TRIES: u32 = 5;

/// One report waiting to be sent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Queued {
    pub id: String,
    pub report: Report,
    /// Its screenshot, a file next to the queue.
    pub picture: Option<PathBuf>,
    pub tries: u32,
    pub queued: Timestamp,
}

/// What became of a report that failed to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// It stays queued.
    Retry,
    /// Tried [`MAX_TRIES`] times, or refused: dropped.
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
            b.sent.retain(|t| *t > now - DAY);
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

    /// Report `id` failed to send because of `why`.
    pub fn failed(&self, id: &str, why: SendFailure) -> Result<Kept> {
        if !why.retry() {
            self.remove(id)?;
            return Ok(match why {
                SendFailure::NotSetUp => Kept::NotSetUp,
                _ => Kept::GaveUp,
            });
        }
        let tries = self.file.update(|b| {
            b.queued.iter_mut().find(|q| q.id == id).map(|q| {
                q.tries += 1;
                q.tries
            })
        })?;
        match tries {
            Some(n) if n < MAX_TRIES => Ok(Kept::Retry),
            _ => {
                self.remove(id)?;
                Ok(Kept::GaveUp)
            }
        }
    }

    /// Reports sent in the 24 hours before `now`, plus every one still queued
    /// (the daily cap counts both).
    pub fn today(&self, now: Timestamp) -> u32 {
        let b = self.file.get();
        let sent = b.sent.iter().filter(|t| **t > now - DAY).count();
        u32::try_from(sent + b.queued.len()).unwrap_or(u32::MAX)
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

/// Try to send everything queued, oldest first, through `tracker`. Stops at
/// the first report that should be retried later (the others would fail too).
pub async fn flush(outbox: &Outbox, tracker: &dyn IssueTracker, now: Timestamp) -> Flushed {
    let mut out = Flushed::default();
    for q in outbox.pending() {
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
        match outbox.failed(&q.id, why) {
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
