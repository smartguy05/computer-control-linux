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

/// Whether `worker` is a background task on the back desk.
pub fn is_background(worker: WorkerId) -> bool {
    worker >= BACKGROUND_BASE
}

use crate::event::WorkerId;
