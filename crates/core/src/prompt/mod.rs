//! Prompt construction. Template text lives in `templates/*.md` so it is easy to review.

mod system;
mod user;

#[cfg(test)]
mod listener_tests;

#[allow(unused_imports)] // C8 (red): used once implemented.
pub(crate) use system::SCREEN_UNSEEN_RULE;
pub(crate) use system::{LISTENER, PROTECT};
pub use system::{SystemPrompt, ToolDoc};
pub use user::{StepContext, StepRecord};
