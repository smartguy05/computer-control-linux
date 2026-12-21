//! Announcing on-screen steps before they run (`voice.narrate_steps`, on under
//! the eyes-free profile): "Clicking Reply.", "Typing.", "Scrolling down.",
//! "Opening Mail.".
//!
//! [`step_line`] builds the words from the step's `message` (or its kind):
//! never coordinates, never the typed text, never a secret
//! (`memory::guard::redact`), cut to a few words like `question::read_back`.
//! [`Narrator::with_steps`](super::Narrator::with_steps) decides which steps
//! are announced: not the ones that will be asked about anyway (under the
//! confirm policy: every step under `every`, the reviewed ones under `risky`),
//! because the question already says it, and on the first step the model's own
//! `say` replaces the announcement (one line per step). [`StepPacer`] keeps a
//! fast run of steps from piling up speech: an announcement that comes too soon
//! after the last, or while the voice is still talking, is dropped.
//!
//! Under `control.pace = "guided"` the announcement plays during the pause
//! before input; the step does not also wait for the speech.

use cc_core::action::Action;
use std::time::{Duration, Instant};

/// Most words in an announcement.
pub const MAX_WORDS: usize = 8;

/// The shortest time between two announcements.
pub const MIN_GAP: Duration = Duration::from_millis(1500);

/// What to say before `action` runs, if it is an on-screen step.
pub fn step_line(action: &Action) -> Option<String> {
    let _ = action;
    todo!("narrate::steps::step_line")
}

/// Drops announcements that would pile up.
#[derive(Debug)]
pub struct StepPacer {
    gap: Duration,
    last: Option<Instant>,
}

impl StepPacer {
    pub fn new(gap: Duration) -> Self {
        Self { gap, last: None }
    }

    /// Whether an announcement may be spoken at `now`; `speaking` is true while
    /// the voice is still saying something (the queue is behind).
    pub fn admit(&mut self, now: Instant, speaking: bool) -> bool {
        let _ = (now, speaking, self.gap, self.last);
        todo!("StepPacer::admit")
    }
}

impl Default for StepPacer {
    fn default() -> Self {
        Self::new(MIN_GAP)
    }
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
