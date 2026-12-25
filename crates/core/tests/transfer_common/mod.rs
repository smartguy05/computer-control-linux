//! A tracker on a clock of its own, for the transfer tables.

#![allow(dead_code)]

use cc_core::traits::{FileEvent, Seen};
use cc_core::transfer::{Ended, How, Kind, Rules, State, Tracker};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

pub const MB: u64 = 1024 * 1024;

pub fn at(name: &str) -> PathBuf {
    PathBuf::from("/home/ann/Downloads").join(name)
}
pub fn created(name: &str, size: u64) -> FileEvent {
    let path = at(name);
    FileEvent::Created { path, size }
}
pub fn grew(name: &str, size: u64) -> FileEvent {
    let path = at(name);
    FileEvent::Grew { path, size }
}
pub fn closed(name: &str, size: u64) -> FileEvent {
    let path = at(name);
    FileEvent::Closed { path, size }
}
pub fn renamed(from: &str, to: &str, size: u64) -> FileEvent {
    let (from, to) = (at(from), at(to));
    FileEvent::Renamed { from, to, size }
}
pub fn removed(name: &str) -> FileEvent {
    FileEvent::Removed { path: at(name) }
}

pub fn left(name: &str) -> FileEvent {
    FileEvent::Left { path: at(name) }
}

/// A file there as the watch began, made and written `secs` after the step (before it
/// when negative).
pub fn seen(name: &str, size: u64, secs: i64) -> Seen {
    let by = Duration::from_secs(secs.unsigned_abs());
    let made = if secs < 0 { step() - by } else { step() + by };
    let path = at(name);
    Seen {
        path,
        size,
        made,
        changed: made,
    }
}

fn step() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_766_500_000)
}

/// Seconds since the step, with the default [`Rules`].
pub struct Run {
    pub tracker: Tracker,
    start: Instant,
    now: f64,
    pub free: Option<u64>,
}

impl Run {
    pub fn new(kind: Kind, there: &[Seen]) -> Self {
        let start = Instant::now();
        Self {
            tracker: Tracker::new(kind, Rules::default(), there, step(), start),
            start,
            now: 0.0,
            free: None,
        }
    }

    pub fn instant(&self) -> Instant {
        self.start + Duration::from_secs_f64(self.now)
    }

    /// The step is a typed command; `named`: it names the file it writes.
    pub fn typed(kind: Kind, named: bool, there: &[Seen]) -> Self {
        let run = Self::new(kind, there);
        Self {
            tracker: run.tracker.by_command(named),
            ..run
        }
    }

    /// A later step of the task, planned and run `secs` after the first.
    pub fn another(&mut self, secs: f64) -> &mut Self {
        assert!(secs >= self.now, "the clock only goes on");
        self.now = secs;
        let now = self.instant();
        self.tracker.another(now);
        self.tracker.hold();
        self.tracker.ran(now);
        self
    }

    /// `event`, `secs` after the step.
    pub fn on(&mut self, secs: f64, event: FileEvent) -> &mut Self {
        assert!(secs >= self.now, "the clock only goes on");
        self.now = secs;
        let now = self.instant();
        self.tracker.on(&event, now);
        self
    }

    pub fn state(&mut self, secs: f64) -> State {
        assert!(secs >= self.now, "the clock only goes on");
        self.now = secs;
        let now = self.instant();
        self.tracker.check(now, self.free)
    }

    #[track_caller]
    pub fn goes_on(&mut self, secs: f64) -> &mut Self {
        assert_eq!(self.state(secs), State::UnderWay, "{secs} s after the step");
        self
    }

    #[track_caller]
    pub fn over(&mut self, secs: f64) -> Ended {
        match self.state(secs) {
            State::Over(ended) => ended,
            other => panic!("{other:?} {secs} s after the step"),
        }
    }

    /// It ends as `how` with these finished files, and stays so.
    #[track_caller]
    pub fn ends(&mut self, secs: f64, how: How, files: &[&str], lost: usize) {
        let ended = self.over(secs);
        let files: Vec<PathBuf> = files.iter().map(|f| at(f)).collect();
        assert_eq!((ended.how, &ended.files, ended.lost), (how, &files, lost));
        assert_eq!(self.tracker.next_check(), None, "no timer afterwards");
        assert_eq!(self.over(secs + 60.0), ended, "one end");
    }
}
