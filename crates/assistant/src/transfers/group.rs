//! What one task started: its downloads and copies have one end.

use super::place::Place;
use super::tell::Line;
use cc_core::event::WorkerId;
use cc_core::transfer::{Ended, How, Kind, Tracker};
use std::sync::Arc;
use std::time::Instant;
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
    pub fn new(kind: Kind, place: Place) -> Self {
        Self {
            kind,
            place,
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
    /// How all of it ended, while its turn still runs or its line waits.
    pub ended: Option<Ended>,
    /// Its end line, until it is said.
    pub line: Option<Line>,
    /// How many of its parts he was shown the end of.
    pub shown: usize,
    /// Nothing is said or shown of it: it only keeps the back desk's browser
    /// open.
    pub silent: bool,
}

/// A held end line.
pub(super) struct Held {
    pub text: String,
    /// All the files were whole as the turn ended.
    pub whole: bool,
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
            ended: None,
            line: None,
            shown: 0,
            silent: false,
        }
    }

    pub fn is_whole(&self) -> bool {
        self.parts.iter().all(|p| match (&p.ended, &p.tracker) {
            (Some(e), _) => matches!(e.how, How::Finished | How::Nothing),
            (None, Some(t)) => t.is_whole(),
            (None, None) => false,
        })
    }

    /// Note the parts that ended with something; whether there are new ones.
    pub fn count_ends(&mut self) -> bool {
        let real = |p: &&Part| p.ended.as_ref().is_some_and(|e| e.how != How::Nothing);
        let ends = self.parts.iter().filter(real).count();
        std::mem::replace(&mut self.shown, ends) < ends
    }

    /// The one end of all its parts, once every one has its own.
    pub fn merged(&self) -> Option<Ended> {
        let ends: Option<Vec<&Ended>> = self.parts.iter().map(|p| p.ended.as_ref()).collect();
        let mut some = ends?.into_iter().filter(|e| e.how != How::Nothing);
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
        How::Finished => 1,
        How::TooLong => 2,
        How::Vanished | How::Stalled => 3,
        How::DiskFull => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_part_is_not_hidden_by_a_finished_one() {
        let part = |how, file: &str| {
            let mut part = Part::new(Kind::Download, Place::default());
            part.ended = Some(Ended {
                how,
                kind: Kind::Download,
                files: vec![file.into()],
                lost: usize::from(how == How::Vanished),
            });
            part
        };
        let mut group = Group::new(0, 0, String::new(), None);
        group.parts = vec![part(How::Finished, "a"), part(How::Vanished, "a")];
        let all = group.merged().unwrap();
        assert_eq!((all.how, all.lost), (How::Vanished, 1));
        assert_eq!(all.files, [std::path::PathBuf::from("a")], "once");
        assert!(!group.is_whole());
        group.parts.push(Part::new(Kind::Copy, Place::default()));
        assert_eq!(group.merged(), None, "one still goes on");
    }
}
