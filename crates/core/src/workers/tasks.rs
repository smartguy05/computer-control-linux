//! The background tasks there are, for the assistant he talks to: so it can
//! say what runs and end one at his word, and never needs the pill, a card or
//! the panel for it. And which words of his the app acts on by itself.

use super::asked::{brings_here, calls_off, names_a_background_stop, stops_the_background};
use super::{BackgroundDoor, Coordinator};
use crate::action::risk::Risk;
use crate::event::WorkerId;
use crate::session::{Answer, interpret};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// A background task that has not ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundTask {
    pub worker: WorkerId,
    /// What it was asked to do. May be the model's words.
    pub request: String,
    /// It waits for the one before it.
    pub waits: bool,
}

/// What lists the tasks.
pub(super) type List = Arc<dyn Fn() -> Vec<BackgroundTask> + Send + Sync>;
/// What ends one; false when there is no such task any more.
pub(super) type Stop = Arc<dyn Fn(WorkerId) -> bool + Send + Sync>;

impl BackgroundDoor {
    /// List tasks with `list` and end one with `stop` from now on.
    pub fn connect_tasks(&self, list: List, stop: Stop) {
        self.ways().tasks = Some((list, stop));
    }

    /// Whether the tasks can be seen from here at all: not before
    /// [`connect_tasks`](Self::connect_tasks), nor for one request in a
    /// terminal, while the running app may have some.
    pub fn sees_tasks(&self) -> bool {
        self.ways().tasks.is_some()
    }

    /// The tasks that have not ended, the running one first. None unless
    /// [`sees_tasks`](Self::sees_tasks).
    pub fn tasks(&self) -> Vec<BackgroundTask> {
        let ways = self.ways().tasks.clone();
        ways.map_or_else(Vec::new, |(list, _)| list())
    }

    /// End task `worker`. Whoever calls this has checked his words
    /// ([`Asked::asks_to_stop`](super::Asked::asks_to_stop)).
    pub fn stop_task(&self, worker: WorkerId) -> bool {
        let ways = self.ways().tasks.clone();
        ways.is_some_and(|(_, stop)| stop(worker))
    }
}

impl Coordinator {
    /// The back desk's tasks that have not ended, the running one first, then
    /// in the order they will run.
    pub fn background_tasks(&self) -> Vec<BackgroundTask> {
        self.background.as_ref().map_or_else(Vec::new, |b| b.list())
    }

    /// End the background task `worker` alone, running or waiting, as called off
    /// ([`was_called_off`](Self::was_called_off)): nothing more is said of it.
    /// False, and nothing done, when there is none.
    pub fn stop_background_task(&self, worker: WorkerId) -> bool {
        self.background.as_ref().is_some_and(|b| b.stop_one(worker))
    }

    /// Whether `said` is, whole, words to end every background task there is, and
    /// there is one ([`stops_the_background`]).
    pub fn stops_background(&self, said: &str) -> bool {
        self.with_requests(|r| !r.is_empty() && stops_the_background(said, r))
    }

    /// Whether `said` is, whole, a stop that names the background, for one task
    /// or all: then it is no stop of the turn on his screen, and no new task.
    pub fn names_background_stop(&self, said: &str) -> bool {
        self.with_requests(|r| !r.is_empty() && names_a_background_stop(said, r))
    }

    fn with_requests<T>(&self, f: impl FnOnce(&[&str]) -> T) -> T {
        let tasks = self.background_tasks();
        let requests: Vec<&str> = tasks.iter().map(|t| t.request.as_str()).collect();
        f(&requests)
    }

    /// Whether `said` is, whole, words the app acts on by itself right now:
    /// [`bring_here`](Self::bring_here) or [`call_off`](Self::call_off) would
    /// take them (`asking` as there), or they are a plain yes or no to the question the
    /// assistant he talks to ended with. Nothing is done. The voice then waits
    /// for no check of whether he has finished or meant us.
    pub fn would_take(&self, said: &str, asking: bool) -> bool {
        let about_it = self
            .chosen_heard(asking)
            .is_some_and(|(_, task)| brings_here(said, &task) || calls_off(said, &task));
        about_it || self.asks_him() && is_plain_answer(said)
    }

    /// The assistant he talks to is at rest, and asked him something last.
    pub fn asks_him(&self) -> bool {
        self.talk.asks()
            && !self.primary_cancel.is_running()
            && self.waiting.load(Ordering::SeqCst) == 0
    }
}

/// "Yes", "yes please", "no thanks", and nothing else.
pub fn is_plain_answer(said: &str) -> bool {
    let words: Vec<String> = said
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    let around = ["no", "nope", "nah", "thanks", "thank", "you", "please"];
    let no = words.iter().any(|w| around[..3].contains(&w.as_str()))
        && words.iter().all(|w| around.contains(&w.as_str()));
    no || interpret(said, Risk::Normal) == Answer::Run
}
