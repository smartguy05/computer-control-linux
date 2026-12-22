//! Model-callable tools (charts, diagrams, apps, calculator…). Implemented in `cc-tools`.

use crate::error::Result;
use async_trait::async_trait;
use std::path::PathBuf;

/// What a tool returns to the agent (and the user).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolOutput {
    /// Result text fed back to the model and shown to the user.
    pub message: String,
    /// Files written (images, drafts…).
    pub files: Vec<PathBuf>,
    /// Ends the turn with `message` as the answer when true.
    pub finish: bool,
}

/// A named capability the model can call with `{"action":"tool","name":…,"args":{…}}`.
#[async_trait]
pub trait Tool: Send + Sync {
    /// Identifier the model uses.
    fn name(&self) -> &'static str;
    /// One-line description plus argument shape, inserted into the system prompt.
    fn usage(&self) -> &'static str;
    /// Whether it puts something on the user's screen (launching an app,
    /// opening a file or page), so it is not run while the screen cannot be
    /// seen (`CoreError::ScreenUnavailable`): nobody could see or use what it
    /// opened, and on a locked computer it would wait behind the lock.
    fn needs_screen(&self) -> bool {
        false
    }
    /// Run the tool.
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput>;
}
