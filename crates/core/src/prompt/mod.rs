//! Prompt construction. Template text lives in `templates/*.md` so it is easy to review.

mod system;
mod user;

pub use system::{SystemPrompt, ToolDoc};
pub use user::{StepContext, StepRecord};
