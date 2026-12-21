//! Memory, from the tools' side: looking things up, and counting what gets used.
//! Nothing here saves a memory: that happens from the user's own words only
//! (`assistant/src/memory/learn.rs`), since the model calling tools also reads the screen.

mod recall;
mod recorded;

pub use recall::Recall;
pub use recorded::{Recorded, uses};
