//! The background tasks there are, for the assistant he talks to: so it can
//! say what runs and end one at his word, and never needs the pill, a card or
//! the panel for it.

use super::{BackgroundDoor, Coordinator};
use crate::event::WorkerId;
use std::sync::Arc;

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
type List = Arc<dyn Fn() -> Vec<BackgroundTask> + Send + Sync>;
/// What ends one; false when there is no such task any more.
type Stop = Arc<dyn Fn(WorkerId) -> bool + Send + Sync>;

impl BackgroundDoor {
    /// List tasks with `list` and end one with `stop` from now on.
    pub fn connect_tasks(&self, _list: List, _stop: Stop) {
        todo!("keep the two ways")
    }

    /// The tasks that have not ended, the running one first. None before
    /// [`connect_tasks`](Self::connect_tasks).
    pub fn tasks(&self) -> Vec<BackgroundTask> {
        todo!("ask the list")
    }

    /// End task `worker`. Whoever calls this has checked his words
    /// ([`Asked::asks_to_stop`](super::Asked::asks_to_stop)).
    pub fn stop_task(&self, _worker: WorkerId) -> bool {
        todo!("ask the stop")
    }
}

impl Coordinator {
    /// The back desk's tasks that have not ended, the running one first, then
    /// in the order they will run.
    pub fn background_tasks(&self) -> Vec<BackgroundTask> {
        todo!("list the queue")
    }

    /// End the background task `worker` alone, running or waiting, as called off
    /// ([`was_called_off`](Self::was_called_off)): nothing more is said of it.
    /// False, and nothing done, when there is none.
    pub fn stop_background_task(&self, _worker: WorkerId) -> bool {
        todo!("end this one")
    }

    /// Whether `said` is, whole, words the app acts on by itself right now:
    /// [`bring_here`](Self::bring_here) or [`call_off`](Self::call_off) would
    /// take them (`asking` as there), or they are a plain yes or no to the question the
    /// assistant he talks to ended with. Nothing is done. The voice then waits
    /// for no check of whether he has finished or meant us.
    pub fn would_take(&self, _said: &str, _asking: bool) -> bool {
        todo!("recognise it")
    }
}
