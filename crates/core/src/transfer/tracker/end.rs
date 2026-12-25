//! Whether it is over, how it ended, and when to look again.

use super::super::names::unfinished;
use super::super::{Ended, FULL_BELOW, How, State};
use super::{Open, Tracker};
use std::path::PathBuf;
use std::time::Instant;

impl Tracker {
    /// The files still to be waited for. An empty one that only holds a place
    /// is none once anything else came.
    pub(super) fn busy(&self) -> impl Iterator<Item = &Open> {
        let alone = self.whole.is_empty() && self.lost.is_empty() && self.left == 0;
        self.open.iter().filter_map(move |(path, open)| {
            let place = !unfinished(self.kind, path) && self.holds_a_place(open.size);
            (alone || !place).then_some(open)
        })
    }

    /// How it stands. `free`: the room left where the files go. Once over it
    /// stays as it ended.
    pub fn check(&mut self, now: Instant, free: Option<u64>) -> State {
        if let Some(ended) = &self.over {
            return State::Over(ended.clone());
        }
        if self.due().is_none_or(|due| now < due) {
            return if self.has_seen() {
                State::UnderWay
            } else {
                State::Waiting
            };
        }
        let busy = self.busy().count();
        let how = self.how(now, busy, free.is_some_and(|f| f < FULL_BELOW));
        // Tried again, and that brought nothing: the first loss is the end.
        let given_up = match how {
            How::Vanished if self.lost.is_empty() => self.given_up.len(),
            _ => 0,
        };
        let mut files: Vec<(u64, PathBuf)> = std::mem::take(&mut self.whole)
            .into_iter()
            .map(|(path, whole)| (whole.number, path))
            .collect();
        files.sort_unstable();
        let ended = Ended {
            how,
            kind: self.kind,
            files: files.into_iter().map(|(_, path)| path).collect(),
            lost: self.lost.len() + busy + given_up,
        };
        self.over = Some(ended.clone());
        State::Over(ended)
    }

    fn how(&self, now: Instant, busy: usize, full: bool) -> How {
        if busy > 0 {
            match full {
                true => How::DiskFull,
                false if now >= self.began + self.rules.cap => How::TooLong,
                false => How::Stalled,
            }
        } else if !self.lost.is_empty() {
            if full { How::DiskFull } else { How::Vanished }
        } else if !self.whole.is_empty() {
            // `cp` and `wget` let go of half a file too when the disk is full.
            if full { How::DiskFull } else { How::Finished }
        } else if self.left > 0 {
            How::Elsewhere
        } else if !self.given_up.is_empty() {
            How::Vanished
        } else {
            How::Nothing
        }
    }

    /// When it is over if nothing more happens; `None` while its step waits.
    fn due(&self) -> Option<Instant> {
        let cap = self.began + self.rules.cap;
        if let Some(changed) = self.busy().map(|f| f.changed).max() {
            return Some(cap.min(changed + self.rules.stall));
        }
        let window = self.window?;
        let still = self.last + self.rules.settle;
        Some(match self.expects {
            true if self.last == self.began => window.until,
            true => still.max(window.until),
            false => still,
        })
    }

    /// When to [`check`](Self::check) next if no event comes; `None` once it
    /// is over, or while its step waits.
    pub fn next_check(&self) -> Option<Instant> {
        if self.over.is_some() {
            return None;
        }
        self.due()
    }
}
