//! One task's downloads and copies, from file events and the time.

use super::names::{final_of, unfinished};
use super::{Ended, FULL_BELOW, How, Kind, Rules, State};
use crate::traits::{FileEvent, Seen};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Files are stamped with a coarser clock than the step's: one made just after
/// it can look a little older.
const CLOCK: Duration = Duration::from_millis(20);

/// A file that is not whole yet.
#[derive(Debug, Clone, Copy)]
struct Open {
    size: u64,
    /// When its size last changed.
    changed: Instant,
}

/// A whole one.
#[derive(Debug, Clone, Copy)]
struct Whole {
    size: u64,
    /// Its place in the order they finished.
    number: u64,
}

/// See the module docs of [`crate::transfer`].
#[derive(Debug)]
pub struct Tracker {
    kind: Kind,
    rules: Rules,
    began: Instant,
    /// Until then a new file is the step's; `None`: the step has not run yet.
    until: Option<Instant>,
    /// No file has come since the latest step.
    expects: bool,
    open: HashMap<PathBuf, Open>,
    whole: HashMap<PathBuf, Whole>,
    finished: u64,
    /// Unfinished files that went away.
    lost: Vec<PathBuf>,
    /// Files that are not the task's.
    others: HashSet<PathBuf>,
    /// When a file last became whole or went away.
    last: Instant,
    over: Option<Ended>,
}

impl Tracker {
    /// A step at `step` (`now`) starts a `kind`. `there`: the files at the
    /// time the watch began. Those not made since the step are not its
    /// files, whatever happens to them.
    pub fn new(kind: Kind, rules: Rules, there: &[Seen], step: SystemTime, now: Instant) -> Self {
        let mut t = Self {
            kind,
            rules,
            began: now,
            until: Some(now + rules.appear),
            expects: true,
            open: HashMap::new(),
            whole: HashMap::new(),
            finished: 0,
            lost: Vec::new(),
            others: HashSet::new(),
            last: now,
            over: None,
        };
        for seen in there {
            if seen.made + CLOCK < step {
                t.others.insert(seen.path.clone());
                continue;
            }
            t.expects = false;
            t.open(&seen.path, seen.size, now);
            // So quick that it may be all there. More of it says otherwise.
            t.close(&seen.path, now);
        }
        t
    }

    /// A later step of the same task starts another: new files are its own
    /// again for [`Rules::appear`].
    pub fn another(&mut self, now: Instant) {
        self.until = Some(now + self.rules.appear);
        self.expects = true;
    }

    /// The step waits (for his answer, for its announcement): new files are
    /// its own until it [ran](Self::ran).
    pub fn hold(&mut self) {
        self.until = None;
    }

    /// The step ran just now.
    pub fn ran(&mut self, now: Instant) {
        self.until = Some(now + self.rules.appear);
    }

    /// The step did not run: no new file is its own.
    pub fn did_not_run(&mut self, now: Instant) {
        self.until = Some(now);
        self.expects = false;
    }

    /// Whether `path` is one of its files.
    pub fn owns(&self, path: &Path) -> bool {
        self.open.contains_key(path) || self.whole.contains_key(path)
    }

    /// Whether all its files are whole now, though more may follow.
    pub fn is_whole(&self) -> bool {
        match &self.over {
            Some(e) => e.how == How::Finished,
            None => !self.whole.is_empty() && self.busy().next().is_none() && self.lost.is_empty(),
        }
    }

    /// Something happened to a file.
    pub fn on(&mut self, event: &FileEvent, now: Instant) {
        if self.over.is_some() {
            return;
        }
        match event {
            FileEvent::Created { path, size } => self.created(path, *size, now),
            FileEvent::Grew { path, size } => self.grew(path, *size, now),
            FileEvent::Closed { path, size } => {
                self.grew(path, *size, now);
                self.close(path, now);
            }
            FileEvent::Renamed { from, to, size } => self.renamed(from, to, *size, now),
            FileEvent::Removed { path } => self.removed(path, now),
        }
    }

    fn created(&mut self, path: &Path, size: u64, now: Instant) {
        if self.owns(path) {
            return self.grew(path, size, now);
        }
        // Its finished file, made beside the partial one or after it went.
        let finished = |p: &PathBuf| final_of(p).as_deref() == Some(path);
        if let Some(at) = self.lost.iter().position(finished) {
            self.lost.remove(at);
        } else if !(self.is_awaited(now) || self.open.keys().any(finished)) {
            self.others.insert(path.to_path_buf());
            return;
        }
        self.others.remove(path);
        self.expects = false;
        self.open(path, size, now);
    }

    /// Whether a new file is the task's: soon after its step, or following the
    /// other files of the same copy.
    fn is_awaited(&self, now: Instant) -> bool {
        let follows = self.kind == Kind::Copy
            && (!self.open.is_empty()
                || !self.whole.is_empty() && now <= self.last + self.rules.settle);
        follows || self.until.is_none_or(|until| now <= until)
    }

    fn open(&mut self, path: &Path, size: u64, now: Instant) {
        self.whole.remove(path);
        let changed = now;
        self.open.insert(path.to_path_buf(), Open { size, changed });
    }

    fn grew(&mut self, path: &Path, size: u64, now: Instant) {
        if let Some(open) = self.open.get_mut(path) {
            if open.size != size {
                *open = Open { size, changed: now };
            }
        } else if self.whole.get(path).is_some_and(|w| w.size != size) {
            // Opened again and written on.
            self.open(path, size, now);
        }
    }

    /// Its writer let go of it: whole, unless its name or its emptiness (the
    /// place Firefox holds) says that it is not.
    fn close(&mut self, path: &Path, now: Instant) {
        let Some(open) = self.open.get(path).copied() else {
            return;
        };
        if unfinished(self.kind, path) || self.holds_a_place(open.size) {
            return;
        }
        self.open.remove(path);
        self.finished += 1;
        self.last = now;
        let whole = Whole {
            size: open.size,
            number: self.finished,
        };
        self.whole.insert(path.to_path_buf(), whole);
    }

    fn holds_a_place(&self, size: u64) -> bool {
        self.kind == Kind::Download && size == 0
    }

    fn renamed(&mut self, from: &Path, to: &Path, size: u64, now: Instant) {
        if !self.owns(from) {
            self.others.remove(from);
            self.open.remove(to);
            self.whole.remove(to);
            self.others.insert(to.to_path_buf());
            return;
        }
        let was_open = self.open.remove(from).is_some();
        self.whole.remove(from);
        self.others.remove(to);
        self.open(to, size, now);
        // From its working name to its own: that is how a download ends.
        if !was_open || unfinished(self.kind, from) {
            self.close(to, now);
        }
    }

    fn removed(&mut self, path: &Path, now: Instant) {
        self.others.remove(path);
        if self.whole.remove(path).is_some() {
            return;
        }
        let Some(open) = self.open.remove(path) else {
            return;
        };
        if !unfinished(self.kind, path) && self.holds_a_place(open.size) {
            return;
        }
        self.last = now;
        if !final_of(path).is_some_and(|f| self.whole.contains_key(&f)) {
            self.lost.push(path.to_path_buf());
        }
    }

    /// The files still to be waited for. An empty one that only holds a place
    /// is none once anything else came.
    fn busy(&self) -> impl Iterator<Item = &Open> {
        let alone = self.whole.is_empty() && self.lost.is_empty();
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
        let busy = self.busy().count();
        let Some(due) = self.due() else {
            return self.going();
        };
        if now < due {
            return self.going();
        }
        let full = free.is_some_and(|f| f < FULL_BELOW);
        let how = if busy > 0 {
            match full {
                true => How::DiskFull,
                false if now >= self.began + self.rules.cap => How::TooLong,
                false => How::Stalled,
            }
        } else if !self.lost.is_empty() {
            if full { How::DiskFull } else { How::Vanished }
        } else if self.whole.is_empty() {
            How::Nothing
        } else {
            How::Finished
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
            lost: self.lost.len() + busy,
        };
        self.over = Some(ended.clone());
        State::Over(ended)
    }

    fn going(&self) -> State {
        if self.open.is_empty() && self.whole.is_empty() && self.lost.is_empty() {
            State::Waiting
        } else {
            State::UnderWay
        }
    }

    /// When it is over if nothing more happens; `None` while its step waits.
    fn due(&self) -> Option<Instant> {
        let cap = self.began + self.rules.cap;
        if let Some(changed) = self.busy().map(|f| f.changed).max() {
            return Some(cap.min(changed + self.rules.stall));
        }
        let until = self.until?;
        if self.whole.is_empty() && self.lost.is_empty() {
            return Some(until);
        }
        let still = self.last + self.rules.settle;
        Some(if self.expects {
            still.max(until)
        } else {
            still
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
