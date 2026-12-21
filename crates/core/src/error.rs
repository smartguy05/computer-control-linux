//! Error type shared by every crate in the workspace.

use thiserror::Error;

/// Result alias using [`CoreError`].
pub type Result<T, E = CoreError> = std::result::Result<T, E>;

/// All failures that cross crate boundaries. Messages are user-facing: keep them short.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("model request failed: {0}")]
    Model(String),
    #[error("could not read the model reply: {0}")]
    Parse(String),
    #[error("invalid action from model: {0}")]
    InvalidAction(String),
    #[error("desktop: {0}")]
    Desktop(String),
    /// Input aimed at an app the user has hidden (its name).
    #[error("{0} is hidden by the user")]
    Hidden(String),
    #[error("audio: {0}")]
    Audio(String),
    #[error("tool `{name}` failed: {message}")]
    Tool { name: String, message: String },
    #[error("config: {0}")]
    Config(String),
    #[error("stopped by user")]
    Cancelled,
    #[error("reached the step limit ({0}) without finishing")]
    StepLimit(usize),
    /// A problem report could not be sent (why, for the outbox; the message is
    /// already free of tokens).
    #[error("could not send the report: {1}")]
    Tracker(crate::traits::SendFailure, String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl CoreError {
    /// Convenience constructor for tool failures.
    pub fn tool(name: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Tool {
            name: name.into(),
            message: message.into(),
        }
    }
}
