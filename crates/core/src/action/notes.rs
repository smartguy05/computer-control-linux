//! The names of the notes the agent loop records between a turn's steps, as
//! `done` actions ([`super::Action::done`]): they tell the model something and
//! are never steps it took.

/// The user took over the screen for a while: he may have typed, clicked or
/// opened anything.
pub const PAUSED: &str = "(paused)";
/// What the user said while the turn ran.
pub const USER_SAID: &str = "(the user said)";
/// The turn has one step left.
pub const LAST_STEP: &str = "(last step)";
/// The same step was tried too often.
pub const REPEATING: &str = "(repeating)";
/// A reply that was no valid action.
pub const INVALID_REPLY: &str = "(invalid reply)";

/// Whether the note called `name` leaves the screen and the keyboard as they
/// were. A take-over does not, nor does a note not known here.
pub fn changes_nothing(name: &str) -> bool {
    [USER_SAID, LAST_STEP, REPEATING, INVALID_REPLY].contains(&name)
}
