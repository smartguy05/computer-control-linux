//! Prompt construction. Template text lives in `templates/*.md` so it is easy to review.

mod system;
mod user;

#[cfg(test)]
mod listener_tests;
#[cfg(test)]
mod own_controls_tests;
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod watched_tests;

pub(crate) use system::{LISTENER, OWN_CONTROLS, PROTECT, SCREEN_UNSEEN_RULE};
pub use system::{SystemPrompt, ToolDoc};
pub(crate) use user::BACKGROUND_NOTE;
pub use user::{StepContext, StepRecord};
