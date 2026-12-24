//! One task's downloads and copies, from file events and the time.

use super::{Kind, Rules, State};
use crate::traits::{FileEvent, Seen};
use std::time::{Instant, SystemTime};

/// See the module docs of [`crate::transfer`].
#[derive(Debug)]
pub struct Tracker {}

impl Tracker {
    /// A step at `step` (`now`) starts a `kind`. `there`: the files at the
    /// time the watch began. Those not changed since the step are not its
    /// files, whatever happens to them.
    pub fn new(
        _kind: Kind,
        _rules: Rules,
        _there: &[Seen],
        _step: SystemTime,
        _now: Instant,
    ) -> Self {
        todo!("what counts as started")
    }

    /// A later step of the same task starts another: new files are its own
    /// again for [`Rules::appear`].
    pub fn another(&mut self, _now: Instant) {
        todo!("a second download of one task")
    }

    /// Something happened to a file.
    pub fn on(&mut self, _event: &FileEvent, _now: Instant) {
        todo!("started, renamed, finished, vanished")
    }

    /// How it stands. `free`: the room left where the files go. Once over it
    /// stays as it ended.
    pub fn check(&mut self, _now: Instant, _free: Option<u64>) -> State {
        todo!("finished, stalled or stopped")
    }

    /// When to [`check`](Self::check) next if no event comes; `None` once it
    /// is over.
    pub fn next_check(&self) -> Option<Instant> {
        todo!("no timer runs without need")
    }
}
