//! Parallel assistants. Requests queue on the primary assistant unless they are
//! marked "in the background" / "meanwhile" / "in parallel". Those run on the back
//! desk (a hidden desktop) when the app has one, one task at a time; otherwise on
//! an extra assistant that shares the screen (up to [`MAX_WORKERS`] in total).

mod coordinator;
mod routing;

pub use coordinator::{AgentFactory, Coordinator};
pub use routing::{Route, route};

/// Most assistants running at the same time, including the primary one.
pub const MAX_WORKERS: usize = 3;

/// Background (back desk) tasks get worker ids from here up.
pub const BACKGROUND_BASE: WorkerId = 1_000_000;

/// Background tasks started by the schedule, not by the user just now, count from here.
pub const SCHEDULED_BASE: WorkerId = 2_000_000;

/// Whether `worker` is a scheduled background task.
pub fn is_scheduled(worker: WorkerId) -> bool {
    worker >= SCHEDULED_BASE
}

/// Whether `worker` is a background task on the back desk (scheduled or not).
pub fn is_background(worker: WorkerId) -> bool {
    worker >= BACKGROUND_BASE
}

use crate::event::WorkerId;
