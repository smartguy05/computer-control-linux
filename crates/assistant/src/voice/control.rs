//! Words the app acts on by itself ("stop that", "do that here", a yes to its
//! question): whole as they are, so the voice waits for no turn check, thinking
//! pause or follow-up check before they are sent (the owner's report,
//! 2026-12-24: 1 to 4 s more, then the model).

use super::{Voice, gate};
use std::sync::Arc;

/// Says whether words are such a phrase now.
pub type Recognise = Arc<dyn Fn(&str) -> bool + Send + Sync>;

impl Voice {
    /// Ask `f` whether what was just heard, without the wake word, is such a
    /// phrase now. It must do nothing: the words are sent like any others.
    pub fn recognise_controls(&self, f: Recognise) {
        let _ = self.controls.set(f);
    }

    /// Whether `heard`, with the wake word or without, is such a phrase now.
    pub(super) fn is_control(&self, heard: &str) -> bool {
        let Some(f) = self.controls.get() else {
            return false;
        };
        match &self.wake_phrase {
            Some(phrase) => f(&gate::strip_wake(heard, phrase)),
            None => f(heard.trim()),
        }
    }
}
