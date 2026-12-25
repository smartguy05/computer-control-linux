//! One task's downloads and copies, from file events and the time. [`end`]:
//! when they are over, and how.

mod end;

use super::names::{final_of, is_browsers, is_partial, unfinished};
use super::{Ended, How, Kind, Rules};
use crate::traits::{FileEvent, Seen};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Files are stamped with a coarser clock than the step's: one made just after
/// it can look a little older.
const CLOCK: Duration = Duration::from_millis(20);

/// A file that was not written for this long before the step is not one that
/// somebody else is writing anyway.
const QUIET: Duration = Duration::from_secs(2);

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

/// How long new files are the step's, once it ran.
#[derive(Debug, Clone, Copy)]
struct Window {
    /// Its first one.
    until: Instant,
    /// Every one.
    early: Instant,
}

/// See the module docs of [`crate::transfer`].
#[derive(Debug)]
pub struct Tracker {
    kind: Kind,
    rules: Rules,
    began: Instant,
    /// `None`: the step has not run yet.
    window: Option<Window>,
    /// The one of the step before, and whether that still expected a file,
    /// until the latest step ran.
    prior: Option<(Window, bool)>,
    /// No file has come since the latest step.
    expects: bool,
    /// A typed command does it ([`by_command`](Self::by_command)).
    command: bool,
    /// The command names the file it writes.
    named: bool,
    open: HashMap<PathBuf, Open>,
    whole: HashMap<PathBuf, Whole>,
    finished: u64,
    /// Unfinished files that went away.
    lost: Vec<PathBuf>,
    /// The ones of attempts before a later step tried again.
    given_up: Vec<PathBuf>,
    /// How many unfinished files were moved out of what is watched.
    left: usize,
    /// Files that are not the task's.
    others: HashSet<PathBuf>,
    /// Files from before the step that nobody was writing. One that is
    /// written now can be what a copy or a command writes over.
    resting: HashSet<PathBuf>,
    /// Files from before the step that were written since, before the watch.
    rewritten: Vec<(PathBuf, u64)>,
    /// When a file last became whole or went away.
    last: Instant,
    over: Option<Ended>,
}

impl Tracker {
    /// A step at `step` (`now`) starts a `kind`. `there`: the files at the
    /// time the watch began. Those not made since the step are not its
    /// files, unless a copy or a command writes over them.
    pub fn new(kind: Kind, rules: Rules, there: &[Seen], step: SystemTime, now: Instant) -> Self {
        let mut t = Self {
            kind,
            rules,
            began: now,
            window: None,
            prior: None,
            expects: true,
            command: false,
            named: false,
            open: HashMap::new(),
            whole: HashMap::new(),
            finished: 0,
            lost: Vec::new(),
            given_up: Vec::new(),
            left: 0,
            others: HashSet::new(),
            resting: HashSet::new(),
            rewritten: Vec::new(),
            last: now,
            over: None,
        };
        t.ran(now);
        for seen in there {
            if seen.made + CLOCK < step {
                t.others.insert(seen.path.clone());
                if seen.changed + QUIET < step {
                    t.resting.insert(seen.path.clone());
                } else if seen.changed + CLOCK >= step {
                    t.rewritten.push((seen.path.clone(), seen.size));
                }
                continue;
            }
            t.at_once(&seen.path, seen.size, now);
        }
        t
    }

    /// So quick that it may be all there. More of it says otherwise.
    fn at_once(&mut self, path: &Path, size: u64, now: Instant) {
        self.take(path, size, now);
        self.close(path, now);
    }

    /// A typed command does it: its files follow each other (`wget a b`), and
    /// it may write over one that was there. `named`: only the file it names
    /// is told of here.
    pub fn by_command(mut self, named: bool) -> Self {
        (self.command, self.named) = (true, named);
        if named {
            for (path, size) in std::mem::take(&mut self.rewritten) {
                self.at_once(&path, size, self.began);
            }
        }
        self
    }

    /// A later step of the same task starts another: new files are its own
    /// again for [`Rules::appear`].
    pub fn another(&mut self, now: Instant) {
        let before = self.window.map(|w| (w, self.expects));
        self.prior = self.prior.or(before);
        self.expects = true;
        self.window = Some(self.window_from(now));
    }

    fn window_from(&self, now: Instant) -> Window {
        Window {
            until: now + self.rules.appear,
            early: now + self.rules.soon,
        }
    }

    /// The step waits (for his answer, for its announcement): new files are
    /// its own until it [ran](Self::ran).
    pub fn hold(&mut self) {
        self.window = None;
    }

    /// The step ran just now. What an attempt before it lost is made up for,
    /// if this one brings something.
    pub fn ran(&mut self, now: Instant) {
        self.window = Some(self.window_from(now));
        if self.prior.take().is_some() {
            self.given_up.append(&mut self.lost);
        }
    }

    /// The step did not run: no new file is its own.
    pub fn did_not_run(&mut self, now: Instant) {
        let closed = Window {
            until: now,
            early: now,
        };
        let (window, expects) = self.prior.take().unwrap_or((closed, false));
        (self.window, self.expects) = (Some(window), expects);
    }

    /// Wait no longer than until `at` for a first file.
    pub fn hurry(&mut self, at: Instant) {
        if let Some(w) = &mut self.window {
            w.until = w.until.min(at);
        }
    }

    /// Whether `path` is one of its files.
    pub fn owns(&self, path: &Path) -> bool {
        self.open.contains_key(path) || self.whole.contains_key(path)
    }

    /// Whether any file of its own has shown up so far.
    pub fn has_seen(&self) -> bool {
        let lost = !self.lost.is_empty() || !self.given_up.is_empty();
        match &self.over {
            Some(e) => e.how != How::Nothing,
            None => lost || self.left > 0 || !self.open.is_empty() || !self.whole.is_empty(),
        }
    }

    /// Whether a file of its own is being written.
    pub fn is_writing(&self) -> bool {
        self.over.is_none() && self.busy().next().is_some()
    }

    /// Whether all its files are whole now, though more may follow.
    pub fn is_whole(&self) -> bool {
        match &self.over {
            Some(e) => e.how == How::Finished,
            None => !self.whole.is_empty() && self.busy().next().is_none() && self.lost.is_empty(),
        }
    }

    /// Whether it stopped partway, with nothing going on any more.
    pub fn is_lost(&self) -> bool {
        match &self.over {
            Some(e) => e.how.is_loss(),
            None => !self.lost.is_empty() && self.busy().next().is_none(),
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
            FileEvent::Left { path } => self.went(path, now),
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
        } else if !(self.is_awaited(path, now) || self.open.keys().any(finished)) {
            self.others.insert(path.to_path_buf());
            return;
        }
        self.take(path, size, now);
    }

    /// `path` is one of its files, and is being written.
    fn take(&mut self, path: &Path, size: u64, now: Instant) {
        self.others.remove(path);
        self.resting.remove(path);
        if std::mem::take(&mut self.expects)
            && let Some(w) = &mut self.window
        {
            // A browser makes two files for one download.
            w.early = w.early.max(now + self.rules.soon);
        }
        self.open(path, size, now);
    }

    /// Whether a new file is the task's: the first one after its step, one soon
    /// after it, or one following the other files of the same copy or command.
    fn is_awaited(&self, path: &Path, now: Instant) -> bool {
        // What his browser fetches meanwhile is not the command's.
        let follows = self.follows(now) && !(self.kind == Kind::Download && is_browsers(path));
        follows
            || self
                .window
                .is_none_or(|w| now <= w.early || self.expects && now <= w.until)
    }

    /// Whether a file now would follow the others of the same copy or command.
    fn follows(&self, now: Instant) -> bool {
        (self.kind == Kind::Copy || self.command)
            && (!self.open.is_empty()
                || !self.whole.is_empty() && now <= self.last + self.rules.settle)
    }

    /// Whether `path`, there before the step and written now, is what the copy
    /// or the command writes over. A browser never does that: it renames.
    fn writes_over(&self, path: &Path, now: Instant) -> bool {
        (self.kind == Kind::Copy || self.command)
            && self.resting.contains(path)
            && !is_partial(path)
            && (self.follows(now)
                || self
                    .window
                    .is_none_or(|w| now <= if self.named { w.until } else { w.early }))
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
        } else if self.writes_over(path, now) {
            self.take(path, size, now);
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
        // A command writes under the final name: an empty one has just begun.
        self.kind == Kind::Download && !self.command && size == 0
    }

    fn renamed(&mut self, from: &Path, to: &Path, size: u64, now: Instant) {
        self.resting.remove(from);
        self.resting.remove(to);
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
        if self.expects {
            // The latest step may have been about this one ("Keep", "Save").
            self.hurry(now + self.rules.soon);
        }
        self.open(to, size, now);
        // From its working name to its own: that is how a download ends.
        if !was_open || unfinished(self.kind, from) {
            self.close(to, now);
        }
    }

    fn removed(&mut self, path: &Path, now: Instant) {
        self.others.remove(path);
        self.resting.remove(path);
        if self.whole.remove(path).is_some() {
            return;
        }
        let Some(open) = self.open.remove(path) else {
            return;
        };
        let empty = self.holds_a_place(open.size);
        if empty && !unfinished(self.kind, path) {
            return;
        }
        self.last = now;
        if final_of(path).is_some_and(|f| self.whole.contains_key(&f)) {
            return;
        }
        if empty {
            // Nothing had come of it (the browser asked where to save it):
            // the real one may still come.
            self.expects |= self.whole.is_empty();
        } else {
            self.lost.push(path.to_path_buf());
        }
    }

    /// `path` was moved out of what is watched.
    fn went(&mut self, path: &Path, now: Instant) {
        self.others.remove(path);
        self.resting.remove(path);
        // A whole one is done wherever it is.
        if let Some(open) = self.open.remove(path)
            && (unfinished(self.kind, path) || !self.holds_a_place(open.size))
        {
            self.last = now;
            self.left += 1;
        }
    }
}
