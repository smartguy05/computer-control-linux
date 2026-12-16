//! Messages between the UI and the rest of the app.

use cc_core::session::Decision;
use cc_core::{Action, AgentEvent};

/// Identifies one pending confirmation.
pub type ConfirmId = u64;

/// Microphone / speaker state shown on the mic button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Idle,
    /// Hands-free: waiting (locally) for the wake word.
    Armed,
    Listening,
    Thinking,
    Speaking,
    /// A live session is open.
    Live,
}

/// Sent to the UI.
#[derive(Debug, Clone)]
pub enum UiEvent {
    Agent(AgentEvent),
    /// Ask the user to approve an input action.
    Confirm {
        id: ConfirmId,
        worker: usize,
        action: Action,
    },
    /// A step that is hard to undo: runs after `seconds` unless the user cancels.
    Review {
        id: ConfirmId,
        worker: usize,
        action: Action,
        reason: String,
        seconds: u32,
    },
    Voice(VoiceState),
    /// What the user said (from STT or the live API).
    UserSaid(String),
    /// Streaming assistant transcript from a live session.
    AssistantPartial(String),
    /// Show the panel, or hide it if it is focused.
    Toggle,
    /// Show the panel.
    Show,
    Notice(String),
}

/// Sent from the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum UiCommand {
    Submit(String),
    /// Start listening once (pipeline) or open/close the live session.
    ToggleVoice,
    StopAll,
    Confirm {
        id: ConfirmId,
        decision: Decision,
    },
    ShowPanel,
    Quit,
}
