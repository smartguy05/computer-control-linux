//! Parallel assistants. Requests queue on the primary assistant unless they start
//! with "meanwhile" / "in parallel", which runs them on an extra assistant (up to
//! [`MAX_WORKERS`] in total), like airglide.

mod coordinator;
mod routing;

pub use coordinator::{AgentFactory, Coordinator};
pub use routing::{Route, route};

/// Most assistants running at the same time, including the primary one.
pub const MAX_WORKERS: usize = 3;
