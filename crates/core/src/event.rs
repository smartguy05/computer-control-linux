//! Events the agent emits while working. The UI, CLI and logs subscribe to these.

use crate::action::{Action, Point, Rect, Shape};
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
        /// The part of the whole desktop it shows, as fractions of the desktop.
        shown: Rect,
    },
    /// Short human-readable status ("Looking at the screen…").
    Status { worker: WorkerId, text: String },
    /// The model proposed an action (before confirmation / execution).
    /// `at` is where a positional action lands, as fractions of the whole desktop
    /// (the action's own fractions are of the screenshot the model saw).
    Planned {
        worker: WorkerId,
        action: Action,
        at: Option<Point>,
    },
    /// The action ran on the desktop.
    Executed { worker: WorkerId, action: Action },
    /// The user skipped a proposed action.
    Skipped { worker: WorkerId, action: Action },
    /// Show the user a location (fractions of the whole desktop, see [`Rect`]).
    Highlight {
        worker: WorkerId,
        rect: Rect,
        message: String,
    },
    /// Show the user several marks (fractions of the whole desktop).
    Annotate {
        worker: WorkerId,
        shapes: Vec<Shape>,
        message: String,
    },
    /// A tool produced output (message plus any files written).
    ToolOutput {
        worker: WorkerId,
        name: String,
        message: String,
        files: Vec<PathBuf>,
    },
    /// More of the final answer while the model is still writing it (the primary
    /// assistant, with `voice.stream_replies`). The `Reply` that follows holds all of it.
    ReplyDelta { worker: WorkerId, text: String },
    /// The answer streamed so far was not a valid reply after all: drop it. The
    /// model is asked again, and its answer comes as usual.
    ReplyAbandoned { worker: WorkerId },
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
            | Self::Annotate { worker, .. }
            | Self::ToolOutput { worker, .. }
            | Self::ReplyDelta { worker, .. }
            | Self::ReplyAbandoned { worker }
            | Self::Reply { worker, .. }
            | Self::Error { worker, .. }
            | Self::Finished { worker } => *worker,
        }
    }
}
