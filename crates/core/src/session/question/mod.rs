//! What is asked aloud before a step runs (SPEC §4.1, §7). Pure text builders:
//! the voice confirmer (cc-assistant) speaks them.
//!
//! Every question prefers the step's own `say`, is specific enough to act on,
//! ends with a question mark, never reads out coordinates, and never reads out a
//! secret value found by [`crate::memory::guard::secret_value`].

use crate::action::Action;
use crate::action::risk::Risk;

#[cfg(test)]
mod tests;

/// Said when an answer was not understood, before asking again.
pub const NOT_CAUGHT: &str = "Sorry, I didn't catch that. Please say yes or no.";

/// Said when a step is skipped because the answer was no, unclear or missing.
pub const WONT_DO: &str = "Okay, I won't do that.";

/// The question for a step under `confirm = "every"`. `previous` is the step
/// before it: for a submit after a `type`, the typed text is read back.
pub fn confirm_question(action: &Action, previous: Option<&Action>, risk: Risk) -> String {
    let _ = (action, previous, risk);
    todo!("confirm_question")
}

/// The question for a step held for review (`confirm = "risky"`), with the
/// reason it was held.
pub fn review_question(
    action: &Action,
    previous: Option<&Action>,
    reason: &str,
    risk: Risk,
) -> String {
    let _ = (action, previous, reason, risk);
    todo!("review_question")
}

/// The question for a background task's step that waits for approval. Its
/// wording is the one cc-assistant has always used.
pub fn background_question(action: &Action) -> String {
    let _ = action;
    todo!("background_question")
}

/// The question for showing a hidden app: "Signal is hidden. Should I show it
/// until we're done?"
pub fn reveal_question(app: &str) -> String {
    let _ = app;
    todo!("reveal_question")
}

/// The one extra question at High risk after a bare yes: "To be sure: should I
/// buy it? Say 'yes, buy it'.", with the verb from [`step_verb`].
pub fn explicit_question(action: &Action, previous: Option<&Action>) -> String {
    let _ = (action, previous);
    todo!("explicit_question")
}

/// The action word for a step, as said in [`explicit_question`] and accepted by
/// [`super::approve::interpret`] at High risk: "buy", "pay", "send", "delete",
/// "install", "allow", or "continue" when the wording names none of them.
pub fn step_verb(action: &Action, previous: Option<&Action>) -> &'static str {
    let _ = (action, previous);
    todo!("step_verb")
}

/// Typed text as it is read back: whitespace collapsed, up to about 200
/// characters in whole words, then "…and N more words". A secret value is not
/// read out at all.
pub fn read_back(text: &str) -> String {
    let _ = text;
    todo!("read_back")
}
