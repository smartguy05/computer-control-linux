//! What one task started: its downloads and copies have one end.

use super::place::Place;
use super::tell::Line;
use super::words;
use cc_core::event::WorkerId;
use cc_core::transfer::{Ended, How, Kind, Tracker};
use cc_tools::wait::Started;
use std::sync::Arc;
use std::time::{Instant, SystemTime};
use tokio::sync::Notify;
use tokio::task::AbortHandle;

/// What became of the step while its watch was still beginning.
#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    Another(Instant),
    Hold,
    Ran(Instant),
    DidNotRun(Instant),
}

/// One watch of a group. Its end, or the group's, ends the watch.
pub(super) struct Part {
    pub kind: Kind,
    pub place: Place,
    /// A typed command does it.
    pub command: bool,
    /// When its step was planned, at the latest.
    pub since: SystemTime,
    /// It stopped before a later step of the task tried again.
    pub given_up: bool,
    /// `None` until the watch has begun.
    pub tracker: Option<Tracker>,
    /// What to tell the tracker once there is one.
    pub later: Vec<Step>,
    /// Its latest step has not run yet.
    pub pending: bool,
    pub ended: Option<Ended>,
    /// Wakes its task: the tracker may be due at another time.
    pub poke: Arc<Notify>,
    pub task: Option<AbortHandle>,
}

impl Drop for Part {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

impl Part {
    pub fn new(kind: Kind, place: Place, command: bool, since: SystemTime) -> Self {
        Self {
            kind,
            place,
            command,
            since,
            given_up: false,
            tracker: None,
            later: vec![Step::Hold],
            pending: true,
            ended: None,
            poke: Arc::default(),
            task: None,
        }
    }

    pub fn step(&mut self, step: Step) {
        self.pending = matches!(step, Step::Hold | Step::Another(_));
        match &mut self.tracker {
            Some(tracker) => tell(tracker, step),
            None => self.later.push(step),
        }
        self.poke.notify_one();
    }

    /// Whether it stopped partway, with nothing going on any more.
    pub fn is_lost(&self) -> bool {
        match &self.ended {
            Some(e) => e.how.is_loss(),
            None => self.tracker.as_ref().is_some_and(Tracker::is_lost),
        }
    }

    /// Whether any file of its step has shown up.
    pub fn has_seen(&self) -> bool {
        match &self.ended {
            Some(e) => e.how != How::Nothing,
            None => self.tracker.as_ref().is_some_and(Tracker::has_seen),
        }
    }

    /// For the `wait_for` tool.
    pub fn started(&self) -> Started {
        let (folders, only) = self.place.target();
        Started {
            kind: self.kind,
            command: self.command,
            folders: folders.to_vec(),
            only: only.map(Into::into),
            since: self.since,
            writing: self.ended.is_none() && self.tracker.as_ref().is_some_and(Tracker::is_writing),
        }
    }

    /// The watch has begun.
    pub fn begin(&mut self, mut tracker: Tracker) {
        for step in self.later.drain(..) {
            tell(&mut tracker, step);
        }
        self.tracker = Some(tracker);
    }
}

fn tell(tracker: &mut Tracker, step: Step) {
    match step {
        // Its files count until it ran.
        Step::Another(now) => {
            tracker.another(now);
            tracker.hold();
        }
        Step::Hold => tracker.hold(),
        Step::Ran(now) => tracker.ran(now),
        Step::DidNotRun(now) => tracker.did_not_run(now),
    }
}

pub(super) struct Group {
    pub id: u64,
    pub worker: WorkerId,
    /// What the task was asked.
    pub request: String,
    /// What he called the thing (`words::thing`).
    pub thing: Option<String>,
    pub parts: Vec<Part>,
    /// The turn that started it is over.
    pub turn_over: bool,
    /// The turn's own end line, held.
    pub reply: Option<Held>,
    /// The turn's end was said, or never came: nothing of it is held.
    pub answered: bool,
    /// How all of it ended, while its turn still runs or its line waits.
    pub ended: Option<Ended>,
    /// Its end line, until it is said.
    pub line: Option<Line>,
    /// Nothing is said or shown of it: it only keeps the back desk's browser
    /// open.
    pub silent: bool,
}

/// A held end line.
pub(super) struct Held {
    pub text: String,
    /// All the files were whole as the turn ended, and it says nothing else.
    pub whole: bool,
}

impl Held {
    /// Whether it says that something still goes on.
    pub fn is_unfinished(&self) -> bool {
        words::says_unfinished(&self.text)
    }
}

impl Group {
    pub fn new(id: u64, worker: WorkerId, request: String, thing: Option<String>) -> Self {
        Self {
            id,
            worker,
            request,
            thing,
            parts: vec![],
            turn_over: false,
            reply: None,
            answered: false,
            ended: None,
            line: None,
            silent: false,
        }
    }

    pub fn is_whole(&self) -> bool {
        self.parts.iter().all(|p| match (&p.ended, &p.tracker) {
            _ if p.given_up => true,
            (Some(e), _) => matches!(e.how, How::Finished | How::Nothing | How::Elsewhere),
            (None, Some(t)) => t.is_whole(),
            (None, None) => false,
        })
    }

    /// Whether any file of it has shown up.
    pub fn has_seen(&self) -> bool {
        self.parts.iter().any(Part::has_seen)
    }

    /// A step starts another one: what stopped before was not the last try.
    pub fn try_again(&mut self, kind: Kind) {
        let lost = |p: &&mut Part| p.kind == kind && p.is_lost();
        self.parts
            .iter_mut()
            .filter(lost)
            .for_each(|p| p.given_up = true);
    }

    /// The one end of all its parts, once every one has its own.
    pub fn merged(&self) -> Option<Ended> {
        let ends: Option<Vec<(&Ended, bool)>> = self
            .parts
            .iter()
            .map(|p| p.ended.as_ref().map(|e| (e, p.given_up)))
            .collect();
        let mut some = ends?;
        some.retain(|(e, _)| e.how != How::Nothing);
        // One that was tried again counts only when that brought nothing.
        if some.iter().any(|(_, given_up)| !given_up) {
            some.retain(|(_, given_up)| !given_up);
        }
        let mut some = some.into_iter().map(|(e, _)| e);
        let Some(first) = some.next() else {
            let kind = self.parts.first().map_or(Kind::Download, |p| p.kind);
            return Some(Ended {
                how: How::Nothing,
                kind,
                files: vec![],
                lost: 0,
            });
        };
        Some(some.fold(first.clone(), |mut all, e| {
            if gravity(e.how) > gravity(all.how) {
                (all.how, all.kind) = (e.how, e.kind);
            }
            for file in &e.files {
                if !all.files.contains(file) {
                    all.files.push(file.clone());
                }
            }
            all.lost += e.lost;
            all
        }))
    }
}

/// Which of two ends he is told of: the worse.
fn gravity(how: How) -> u8 {
    match how {
        How::Nothing => 0,
        // Saved elsewhere, where another step's watch may have seen it come.
        How::Elsewhere => 1,
        How::Finished => 2,
        How::TooLong => 3,
        How::Vanished | How::Stalled => 4,
        How::DiskFull => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(how: How, file: &str) -> Part {
        let since = SystemTime::now();
        let mut part = Part::new(Kind::Download, Place::default(), false, since);
        part.ended = Some(Ended {
            how,
            kind: Kind::Download,
            files: vec![file.into()],
            lost: usize::from(how == How::Vanished),
        });
        part
    }

    fn group(parts: Vec<Part>) -> Group {
        let mut group = Group::new(0, 0, String::new(), None);
        group.parts = parts;
        group
    }

    #[test]
    fn a_stopped_part_is_not_hidden_by_a_finished_one() {
        let mut group = group(vec![part(How::Finished, "a"), part(How::Vanished, "a")]);
        let all = group.merged().unwrap();
        assert_eq!((all.how, all.lost), (How::Vanished, 1));
        assert_eq!(all.files, [std::path::PathBuf::from("a")], "once");
        assert!(!group.is_whole());
        let since = SystemTime::now();
        let more = Part::new(Kind::Copy, Place::default(), false, since);
        group.parts.push(more);
        assert_eq!(group.merged(), None, "one still goes on");
    }

    /// The mirror failed, the next one had it.
    #[test]
    fn a_try_that_stopped_is_made_up_for_by_the_next() {
        for (next, how, lost) in [
            (How::Finished, How::Finished, 0),
            (How::Stalled, How::Stalled, 0),
            (How::Nothing, How::Vanished, 1),
        ] {
            let mut group = group(vec![part(How::Vanished, "a")]);
            group.try_again(Kind::Download);
            group.parts.push(part(next, "b"));
            let all = group.merged().unwrap();
            assert_eq!((all.how, all.lost), (how, lost), "{next:?}");
        }
        // Two at once: the one that stops later is told.
        let mut group = group(vec![part(How::Finished, "a")]);
        group.try_again(Kind::Download);
        group.parts.push(part(How::Vanished, "b"));
        assert_eq!(group.merged().unwrap().how, How::Vanished);
    }

    /// Moved from the folder of one watch into that of another.
    #[test]
    fn a_file_saved_elsewhere_is_told_by_who_saw_it_come() {
        let group = group(vec![part(How::Elsewhere, "a"), part(How::Finished, "b")]);
        assert_eq!(group.merged().unwrap().how, How::Finished);
    }
}
