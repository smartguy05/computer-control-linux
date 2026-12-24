//! Parallel assistants. Requests queue on the primary assistant unless they are
//! marked "in the background" / "meanwhile" / "in parallel". Those run on the back
//! desk (a hidden desktop) when the app has one, one task at a time; otherwise on
//! an extra assistant that shares the screen (up to [`MAX_WORKERS`] in total).

mod asked;
mod chosen;
mod coordinator;
mod door;
mod queue;
mod routing;
mod tasks;
mod telling;

pub use asked::{Asked, Where, stops_the_background};
pub use coordinator::{AgentFactory, Coordinator};
pub use door::{BACKGROUND_TASKS_TOOL, BACKGROUND_TOOL, BackgroundDoor, Handed};
pub use routing::{Route, route};
pub use tasks::{BackgroundTask, is_plain_answer};
pub(crate) use telling::Telling;

/// Most assistants running at the same time, including the primary one.
pub const MAX_WORKERS: usize = 3;

/// Background (back desk) tasks get worker ids from here up.
pub const BACKGROUND_BASE: WorkerId = 1_000_000;

/// Background tasks started by the schedule, not by the user just now, count from here.
pub const SCHEDULED_BASE: WorkerId = 2_000_000;

/// Background tasks the assistant he talks to started with its `background`
/// tool count from here, up to [`SCHEDULED_BASE`]: he asked for them, but
/// their words are the model's.
pub const HANDED_BASE: WorkerId = 1_500_000;

/// The same without a back desk, on an extra assistant beside him: from here
/// up to [`BACKGROUND_BASE`].
pub const HANDED_EXTRA_BASE: WorkerId = 500_000;

/// Whether `worker` is a back desk task the assistant he talks to started
/// with a tool, which confirms it (its start is not said again).
pub fn is_handed(worker: WorkerId) -> bool {
    (HANDED_BASE..SCHEDULED_BASE).contains(&worker)
}

/// Whether the model wrote `worker`'s request, so it is never taken for his
/// words (what is learnt about him, a problem report).
pub fn is_model_worded(worker: WorkerId) -> bool {
    (HANDED_EXTRA_BASE..BACKGROUND_BASE).contains(&worker) || worker >= HANDED_BASE
}

/// Whether `worker` is a scheduled background task.
pub fn is_scheduled(worker: WorkerId) -> bool {
    worker >= SCHEDULED_BASE
}

/// Whether `worker` is a background task on the back desk (scheduled or not).
pub fn is_background(worker: WorkerId) -> bool {
    worker >= BACKGROUND_BASE
}

use crate::event::WorkerId;
