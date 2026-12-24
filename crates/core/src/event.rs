//! Events the agent emits while working. The UI, CLI and logs subscribe to these.

use crate::action::{Action, Point, Rect, Shape};
use crate::traits::Confirm;
use std::path::PathBuf;

/// Identifies one assistant (worker). The primary assistant is `0`.
pub type WorkerId = usize;

/// What the agent will do with a planned step before it runs, decided by the
/// agent itself (with the same step before it that its question uses), so a
/// listener never has to guess (`narrate::steps` announces only `Runs` input
/// steps).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepPlan {
    /// It runs without a question (and every step that is not input).
    #[default]
    Runs,
    /// The confirm policy asks about it first: the question says what it does.
    Asked,
    /// It will not run: a secret it would type, desktop input is off, or it
    /// needs the screen while that cannot be seen (any kind of step then).
    Refused,
}

/// Progress and results streamed from an agent turn.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// A turn started for `prompt`.
    Started { worker: WorkerId, prompt: String },
    /// The turn that just started goes on with a task from the background: its
    /// prompt may quote a question of ours, so it is not all his own words
    /// (nothing is learnt from it, or reported as said by him).
    Carried { worker: WorkerId },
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
    /// `plan` is what the agent will do with it before it runs.
    Planned {
        worker: WorkerId,
        action: Action,
        at: Option<Point>,
        plan: StepPlan,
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
    /// The tool now running handed `task` to another assistant. Its
    /// `ToolOutput`, which tells the user, comes next, and only then anything of `task`.
    Handed { worker: WorkerId, task: WorkerId },
    /// A tool produced output (message plus any files written). `confirm` says
    /// who tells the user what it set up; the message itself is never spoken.
    ToolOutput {
        worker: WorkerId,
        name: String,
        message: String,
        files: Vec<PathBuf>,
        confirm: Confirm,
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
            | Self::Handed { worker, .. }
            | Self::ToolOutput { worker, .. }
            | Self::ReplyDelta { worker, .. }
            | Self::ReplyAbandoned { worker }
            | Self::Reply { worker, .. }
            | Self::Error { worker, .. }
            | Self::Carried { worker }
            | Self::Finished { worker } => *worker,
        }
    }
}
