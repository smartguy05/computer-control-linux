//! The way from a turn to the background: what the `background` tool (and a
//! schedule for "now") opens to start a task at once, on the same path as
//! "in the background, …" ([`Coordinator::start_background`](super::Coordinator::start_background)).
//!
//! The tools are built before the coordinator, so the session connects it
//! later; until then (one request in a terminal) nothing can start.

use super::tasks::{List, Stop};
use crate::action::risk::Consent;
use crate::event::WorkerId;
use std::sync::{Arc, Mutex, MutexGuard};

/// The name of the tool that starts a background task now.
pub const BACKGROUND_TOOL: &str = "background";

/// The name of the tool that lists the background tasks and stops one.
pub const BACKGROUND_TASKS_TOOL: &str = "background_tasks";

/// A task handed to the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handed {
    pub worker: WorkerId,
    /// Another task is still running: this one starts after it.
    pub waits: bool,
}

type Start = Arc<dyn Fn(&str, Consent) -> Option<Handed> + Send + Sync>;

/// See the module docs. Clones share the connection.
#[derive(Clone, Default)]
pub struct BackgroundDoor(Arc<Mutex<Ways>>);

#[derive(Default)]
pub(super) struct Ways {
    /// For what he asked for in the background.
    asked: Option<Start>,
    /// For what the assistant chose it for.
    chosen: Option<Start>,
    /// What lists the tasks, and ends one (`tasks.rs`).
    pub(super) tasks: Option<(List, Stop)>,
}

impl BackgroundDoor {
    pub(super) fn ways(&self) -> MutexGuard<'_, Ways> {
        self.0.lock().unwrap()
    }

    /// Start tasks with `start` from now on (`None` from it: no room now).
    pub fn connect(&self, start: Start) {
        self.0.lock().unwrap().asked = Some(start);
    }

    /// Whether tasks can start here at all.
    pub fn is_connected(&self) -> bool {
        self.0.lock().unwrap().asked.is_some()
    }

    /// Start the tasks the assistant chooses the background for by itself with
    /// `start`. Connected only where there is a back desk and
    /// `background.by_context` is on: without one it would take his screen.
    pub fn connect_chosen(&self, start: Start) {
        self.0.lock().unwrap().chosen = Some(start);
    }

    /// Whether the assistant may choose the background by itself here.
    pub fn chooses(&self) -> bool {
        self.0.lock().unwrap().chosen.is_some()
    }

    /// Start `request`, his own words ([`Asked::task`](super::Asked::task)), in
    /// the background the assistant chose. `None`: nothing was started.
    pub fn start_chosen(&self, request: &str, consent: Consent) -> Option<Handed> {
        let start = self.0.lock().unwrap().chosen.clone()?;
        start(request, consent)
    }

    /// Start `request` in the background now, with what his words allowed the
    /// turn that hands it over. `None`: nothing was started.
    pub fn start(&self, request: &str, consent: Consent) -> Option<Handed> {
        let start = self.0.lock().unwrap().asked.clone()?;
        start(request, consent)
    }
}
