//! Turning a spoken answer to "Should I …?" into a decision (SPEC §4.2).
//!
//! Fail safe: when in doubt the answer is not [`Answer::Run`].
//!
//! The rule, in order (the implementer documents the word lists here):
//! 1. Normalise: case, punctuation (curly apostrophes too), whitespace and filler
//!    ("um", "uh", "er", "well", "please"). "okay" is an answer, never filler.
//!    The wake word is removed by the caller with [`without_wake`].
//! 2. Any standalone stop-word ("stop", "cancel", "never mind", "forget it",
//!    "quit") gives [`Answer::Stop`], whatever else was said.
//! 3. Any negation, hesitation or correction ("no", "don't", "not", "wait",
//!    "hold on", "maybe", "I guess", "but", …) gives [`Answer::Skip`]. "No problem"
//!    and "no worries" are Skip too: a no-word always wins.
//! 4. Explain and Repeat phrases count only when they are the whole answer.
//! 5. [`Answer::Run`] only when the **whole** utterance is made of affirmative
//!    phrases and a few allowed words, not when a yes-word appears somewhere in it.
//!    A question ("yes?") is never Run. At [`Risk::High`] it also needs a yes-word
//!    plus an action word ("yes, buy it"); see [`needs_explicit_yes`].
//! 6. Anything else is [`Answer::Unclear`].
//!
//! Hook for later: a model check (`traits::Judge`) may look at Unclear answers,
//! but it must fail closed: a timeout or error stays Unclear, never Run.

use crate::action::risk::Risk;

#[cfg(test)]
mod fuzz_tests;
#[cfg(test)]
mod tests;

/// What the user meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Answer {
    /// Do the step.
    Run,
    /// Don't do this step; the turn goes on.
    Skip,
    /// Stop the whole request.
    Stop,
    /// Ask the question again.
    Repeat,
    /// Explain what the step will do, then ask again.
    Explain,
    /// Not an answer (noise, a TV, a buried yes, or a bare yes at High risk).
    Unclear,
}

/// What `transcript` means as an answer to a step of risk `level`. Total and
/// panic-free on any text.
pub fn interpret(transcript: &str, level: Risk) -> Answer {
    let _ = (transcript, level);
    todo!("interpret")
}

/// The answer was a clear yes, but `level` is High and it lacked the action word
/// ("yeah", "go ahead", "send it"): the caller asks once more, "To be sure: should
/// I buy it? Say 'yes, buy it'." Always false at Normal risk, and false for
/// anything that is not a clear yes.
pub fn needs_explicit_yes(transcript: &str, level: Risk) -> bool {
    let _ = (transcript, level);
    todo!("needs_explicit_yes")
}

/// `transcript` without the wake phrase's words, wherever they appear as a whole
/// sequence ("Juniper, yes" → "yes"), ignoring case and punctuation. An empty
/// phrase leaves the transcript as it is. Exact words only: a misheard wake word
/// stays, and the answer is then Unclear and asked again.
pub fn without_wake(transcript: &str, phrase: &str) -> String {
    let _ = (transcript, phrase);
    todo!("without_wake")
}
