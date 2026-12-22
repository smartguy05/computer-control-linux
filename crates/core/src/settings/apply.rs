//! After Save: what to do with the running assistant.
//!
//! The honest mechanism is a restart of the session through the quit/start
//! path (`cc_assistant::session::run_restartable`). Nothing in progress is
//! dropped silently: while a request runs, a step waits for approval or a
//! background task works, the window asks first ([`question`]) and the user
//! picks [`NOW`] or [`LATER`]. Restarting now stops what is running and skips
//! a waiting step: it never approves one.

use super::form::Outcome;

/// The button that restarts at once.
pub const NOW: &str = "Restart now";
/// The button that leaves the new settings for the next start.
pub const LATER: &str = "Later";

/// What the running assistant is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Busy {
    /// A request is being carried out.
    pub turn: bool,
    /// A step waits for the user's approval (a card, a countdown or a spoken question).
    pub approval: bool,
    /// A background task is running or queued.
    pub background: bool,
}

impl Busy {
    pub fn any(self) -> bool {
        self.turn || self.approval || self.background
    }
}

/// What the window does after Save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Apply {
    /// Nothing to tell the assistant (nothing saved, nothing that needs a
    /// restart, or no assistant running).
    Nothing,
    /// Restart the assistant now: it is idle.
    Restart,
    /// Ask the user first ([`question`]): the assistant is busy.
    Ask(Busy),
}

/// The decision for `outcome`, given whether an assistant is running and what it is doing.
pub fn decide(outcome: &Outcome, running: bool, busy: Busy) -> Apply {
    let _ = (outcome, running, busy);
    todo!("settings: apply::decide")
}

/// The question asked before a restart while `busy`, in plain words: what
/// restarting now would stop.
pub fn question(busy: Busy) -> String {
    let _ = busy;
    todo!("settings: apply::question")
}
