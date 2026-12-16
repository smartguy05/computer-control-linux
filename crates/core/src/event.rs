//! Events the agent emits while working. The UI, CLI and logs subscribe to these.

use crate::action::{Action, Rect};
use std::path::PathBuf;

/// Identifies one assistant (worker). The primary assistant is `0`.
pub type WorkerId = usize;

/// Progress and results streamed from an agent turn.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// A turn started for `prompt`.
    Started { worker: WorkerId, prompt: String },
    /// A screenshot was captured and sent to the model (JPEG).
    Screen {
        worker: WorkerId,
        jpeg: std::sync::Arc<[u8]>,
        width: u32,
        height: u32,
    },
    /// Short human-readable status ("Looking at the screen…").
    Status { worker: WorkerId, text: String },
    /// The model proposed an action (before confirmation / execution).
    Planned { worker: WorkerId, action: Action },
    /// The action ran on the desktop.
    Executed { worker: WorkerId, action: Action },
    /// The user skipped a proposed action.
    Skipped { worker: WorkerId, action: Action },
    /// Show the user a location (fractions of the screen, see [`Rect`]).
    Highlight {
        worker: WorkerId,
        rect: Rect,
        message: String,
    },
    /// A tool produced output (message plus any files written).
    ToolOutput {
        worker: WorkerId,
        name: String,
        message: String,
        files: Vec<PathBuf>,
    },
    /// Final answer of the turn; also spoken when voice output is on.
    Reply { worker: WorkerId, text: String },
    /// The turn failed.
    Error { worker: WorkerId, message: String },
    /// The turn ended (after `Reply` or `Error`).
    Finished { worker: WorkerId },
}

impl AgentEvent {
    /// The worker this event belongs to.
    pub fn worker(&self) -> WorkerId {
        match self {
            Self::Started { worker, .. }
            | Self::Screen { worker, .. }
            | Self::Status { worker, .. }
            | Self::Planned { worker, .. }
            | Self::Executed { worker, .. }
            | Self::Skipped { worker, .. }
            | Self::Highlight { worker, .. }
            | Self::ToolOutput { worker, .. }
            | Self::Reply { worker, .. }
            | Self::Error { worker, .. }
            | Self::Finished { worker } => *worker,
        }
    }
}
