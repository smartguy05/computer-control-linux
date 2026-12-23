//! Reminders and scheduled background tasks (`schedule.json`).
//!
//! Everything here takes the time as an argument; the daemon's runner supplies it.

mod job;
mod say;
mod store;
mod title;

pub use job::{Job, JobKind, Repeat, Weekday};
pub use say::{clock, now_line, when};
pub use store::{Due, MAX_JOBS, NewJob, Schedule};
pub use title::checked_title;
