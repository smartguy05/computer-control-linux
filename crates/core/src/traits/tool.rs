//! Model-callable tools (charts, diagrams, apps, calculator…). Implemented in `cc-tools`.

use crate::error::Result;
use crate::workers::Asked;
use async_trait::async_trait;
use std::path::PathBuf;

/// Who tells the user what a tool set up.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Confirm {
    /// The model, in its answer (or nobody: a lookup sets up nothing).
    #[default]
    Model,
    /// The app says this line at once: one short plain sentence
    /// (`crate::spoken::naming`), never the tool's whole `message`.
    Say(String),
    /// The app says it as it happens (a background task's start).
    Elsewhere,
}

/// What a tool returns to the agent (and the user).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolOutput {
    /// Result text fed back to the model and shown to the user.
    pub message: String,
    /// Files written (images, drafts…).
    pub files: Vec<PathBuf>,
    /// Ends the turn when true: with `message` as the answer, or with none
    /// when the app itself tells the user (`confirm`).
    pub finish: bool,
    /// Who tells the user what was set up. The full text is `message`, for
    /// the panel, the card and the model.
    pub confirm: Confirm,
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
    /// [`run`](Self::run), knowing what the user himself asked for: for a tool
    /// whose use must follow from his words, not the model's. A wrapper must
    /// pass it on.
    async fn run_for(&self, args: serde_json::Value, asked: &Asked) -> Result<ToolOutput> {
        let _ = asked;
        self.run(args).await
    }
}
