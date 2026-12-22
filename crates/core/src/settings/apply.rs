//! After Save: what to do with the running assistant.
//!
//! The honest mechanism is a restart of the session through the quit/start
//! path (`cc_assistant::session::run_restartable`). Nothing in progress is
//! dropped silently: while a request runs, a step waits for approval or a
//! background task works, the window asks first ([`question`]) and the user
//! picks [`NOW`] or [`LATER`]. Restarting now stops what is running and skips
//! a waiting step: it never approves one.
//!
//! Before any restart the platform checks that the saved settings can start
//! the assistant (the chosen model's key is there, …; [`checked`]): when they
//! cannot, nothing is restarted, so the assistant keeps running on the
//! settings it started with and the window says what to fix.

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Apply {
    /// Nothing to tell the assistant (nothing saved, nothing that needs a
    /// restart, or no assistant running).
    Nothing,
    /// Restart the assistant now: it is idle.
    Restart,
    /// Ask the user first ([`question`]): the assistant is busy.
    Ask(Busy),
    /// No restart: the assistant would not start with the saved settings
    /// (why, in plain words).
    Blocked(String),
}

/// The decision for `outcome`, given whether an assistant is running and what it is doing.
pub fn decide(outcome: &Outcome, running: bool, busy: Busy) -> Apply {
    match outcome {
        Outcome::Saved { restart: true, .. } if running => {
            if busy.any() {
                Apply::Ask(busy)
            } else {
                Apply::Restart
            }
        }
        _ => Apply::Nothing,
    }
}

/// `decision` once the platform has checked that the saved settings can start
/// the assistant (`start`): a change that needs a restart is never restarted
/// into settings that cannot start.
pub fn checked(outcome: &Outcome, decision: Apply, start: Result<(), String>) -> Apply {
    match (outcome, start) {
        (Outcome::Saved { restart: true, .. }, Err(why)) => Apply::Blocked(why),
        _ => decision,
    }
}

/// What the window says after Save, once `decision` is known: the outcome,
/// then what happens to the running assistant.
pub fn status(outcome: &Outcome, decision: Apply, running: bool) -> String {
    let mut text = outcome.message();
    let restart = matches!(outcome, Outcome::Saved { restart: true, .. });
    match decision {
        Apply::Restart => text.push_str(" Restarting the assistant now."),
        Apply::Ask(_) => {}
        Apply::Blocked(why) => {
            text.push_str(&format!(
                " But the assistant would not start with these settings: {}.",
                why.trim_end_matches('.')
            ));
            if running {
                text.push_str(" It keeps running with the settings it started with.");
            }
            text.push_str(" Fix this here, then press Save again.");
        }
        Apply::Nothing if restart && !running => {
            text.push_str(" They apply the next time the assistant starts.")
        }
        Apply::Nothing => {}
    }
    text
}

/// What the window says when the user picks [`LATER`].
pub const LATER_STATUS: &str = "Saved. The new settings apply the next time the assistant starts.";

/// The question asked before a restart while `busy`, in plain words: what
/// restarting now would stop.
pub fn question(busy: Busy) -> String {
    let mut stops = Vec::new();
    if busy.approval {
        stops.push("skip the step that waits for your answer (it will not be done)");
    }
    if busy.turn {
        stops.push("stop the request it is working on");
    }
    if busy.background {
        stops.push("stop the background task");
    }
    let what = match stops.as_slice() {
        [] => "restart the assistant".to_string(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    format!(
        "The new settings need the assistant to restart. Restarting now will {what}. \
         Choose \"{NOW}\" to restart now, or \"{LATER}\" to use them the next time it starts. \
         Restart now?"
    )
}
