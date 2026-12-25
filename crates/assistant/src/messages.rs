//! Messages between the UI and the rest of the app (the GTK panel, the overlay
//! and the assistant). `cc_ui` re-exports them at their old paths.

use cc_core::action::about::About;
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
    /// Hands-free, just after a reply: a follow-up needs no wake word.
    FollowUp,
    Listening,
    Thinking,
    Speaking,
    /// A live session is open.
    Live,
}

/// Where a Stop came from (the log's one line per Stop says it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopSource {
    /// A key: the stop shortcut (on Windows also the big key held).
    Shortcut,
    /// The pill's or the panel's stop button, or Esc twice.
    Button,
    Tray,
    /// His own words, spoken (or typed where he could have said them).
    Voice,
    /// `<app> stop`.
    Pipe,
    /// [`UiCommand::StopAll`]: whoever sent it did not say.
    Unsaid,
}

/// Sent to the UI.
#[derive(Debug, Clone)]
pub enum UiEvent {
    Agent(AgentEvent),
    /// Ask the user to approve an input action (`confirm = "every"`).
    Confirm {
        id: ConfirmId,
        worker: usize,
        action: Action,
        /// What approving it does, as for [`UiEvent::Review`].
        about: About,
    },
    /// A step that is hard to undo: runs after `seconds` unless the user cancels.
    Review {
        id: ConfirmId,
        worker: usize,
        action: Action,
        reason: String,
        seconds: u32,
        /// What approving it does, in plain words (the content at stake and,
        /// for a background task, where): what the card, the panel's bar and
        /// the spoken question show (`confirm::review_text`).
        about: About,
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
    /// A background task finished: a card with the app's buttons (`key=Label`).
    HandOff {
        id: u64,
        title: String,
        summary: String,
        buttons: Vec<String>,
    },
    /// Take down a card that was answered by voice.
    DismissCard(u64),
    /// Background tasks running or queued (the pill's chip).
    Background(usize),
    /// Whether a background task's step waits for the user's answer (sent by
    /// `UiConfirmer` as the first such card goes up and as the last is
    /// answered): the chip and the panel say so.
    BackgroundWaiting(bool),
    /// Open the live view of the back desk.
    Peek(crate::peek::PeekLink),
    /// The sensitive apps and what is allowed now, as JSON for the pill's menu.
    Privacy(String),
    /// Open the settings window (or raise it): only ever after the user's own
    /// [`UiCommand::Settings`] (the tray, the panel's button, `<app> settings`).
    Settings,
    /// A Stop took effect, with the voice's resting state. The foreground rests
    /// from here on: the overlay is told its whole resting state again (never a
    /// difference), and what the stopped turns still send is not shown.
    /// Followed by `Notice("Stopped.")`.
    Stopped(VoiceState),
}

/// Sent from the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum UiCommand {
    Submit(String),
    /// Start listening once (pipeline) or open/close the live session.
    ToggleVoice,
    /// [`StopFrom`](Self::StopFrom) with [`StopSource::Unsaid`].
    StopAll,
    /// Stop everything in the foreground: speech, any listening but for the
    /// wake word, the turn and its queued steps, its cards.
    StopFrom(StopSource),
    Confirm {
        id: ConfirmId,
        decision: Decision,
    },
    ShowPanel,
    /// A button on a hand-off or background-review card.
    Card {
        id: u64,
        button: String,
    },
    /// Open the live view of the back desk.
    PeekBackground,
    /// Stop the background task (the foreground keeps going).
    StopBackground,
    /// The pill's hidden-apps menu: `action` is mark | unmark | allow | hide;
    /// `seconds` is for allow (0 = until hidden again).
    Privacy {
        app: String,
        action: String,
        seconds: u32,
    },
    /// The user asked for the settings window (tray › Settings…, the panel's
    /// button, `<app> settings`): the session sends [`UiEvent::Settings`].
    Settings,
    /// Restart for new settings: every turn stops (a waiting step is skipped,
    /// never run), then the session ends as for `Quit` but keeps the UI
    /// channel open and hands its channels back
    /// (`session::run_restartable` returns `Ended::Restart`).
    Restart,
    Quit,
}
