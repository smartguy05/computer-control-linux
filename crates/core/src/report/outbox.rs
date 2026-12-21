//! Reports waiting to be sent, and the count of reports sent, in a private
//! data file (`StoreFile`, JSON). Only the redacted [`Report`] is kept; its
//! screenshot is a file next to it with private permissions. Retried on start
//! and now and then, oldest first, at most [`MAX_TRIES`] times; a report the
//! tracker will never take (bad token, no such repository) is dropped at once
//! and the user is told once that reporting is not set up.

use super::build::Report;
use super::deliver::{Delivered, deliver};
use crate::error::Result;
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

/// The queue in `dir` (`outbox.json` and its pictures).
pub struct Outbox {
    #[allow(dead_code)]
    dir: PathBuf,
}

impl Outbox {
    /// The outbox in `dir` (created when first written).
    pub fn open(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }

    /// Queue `report` (and its JPEG) at `now`; its id.
    pub fn push(&self, report: &Report, picture: Option<&[u8]>, now: Timestamp) -> Result<String> {
        let _ = (report, picture, now);
        todo!("problem reports: queue")
    }

    /// What waits, oldest first.
    pub fn pending(&self) -> Vec<Queued> {
        todo!("problem reports: pending")
    }

    /// Report `id` was sent at `now`: it and its picture are removed.
    pub fn done(&self, id: &str, now: Timestamp) -> Result<()> {
        let _ = (id, now);
        todo!("problem reports: done")
    }

    /// A report sent straight away (never queued), for the daily count.
    pub fn record_sent(&self, now: Timestamp) -> Result<()> {
        let _ = now;
        todo!("problem reports: record sent")
    }

    /// Report `id` failed to send because of `why`.
    pub fn failed(&self, id: &str, why: SendFailure) -> Result<Kept> {
        let _ = (id, why);
        todo!("problem reports: failed")
    }

    /// Reports sent in the 24 hours before `now`, plus every one still queued
    /// (the daily cap counts both).
    pub fn today(&self, now: Timestamp) -> u32 {
        let _ = now;
        todo!("problem reports: today")
    }
}

/// Try to send everything queued, oldest first, through `tracker`. Stops at
/// the first report that should be retried later (the others would fail too).
pub async fn flush(outbox: &Outbox, tracker: &dyn IssueTracker, now: Timestamp) -> Flushed {
    let _ = (outbox, tracker, now, deliver);
    todo!("problem reports: flush")
}

#[cfg(test)]
#[path = "outbox_tests.rs"]
mod tests;
