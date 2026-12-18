//! Reminders and scheduled tasks in the daemon.
//!
//! - [`runner`]: finds what is due and hands it over, against the wall clock
//! - [`deliver`]: says it, shows its card, starts the task
//! - [`phrases`]: "snooze ten minutes", "done"

mod deliver;
mod phrases;
mod runner;

pub use deliver::{CARD_BASE, Reminders};
