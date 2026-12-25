//! Words the app acts on by itself ("stop that", "do that here", a yes to its
//! question): whole as they are, so the voice waits for no turn check, thinking
//! pause or follow-up check before they are sent (the owner's report,
//! 2026-12-24: 1 to 4 s more, then the model).

use super::{Voice, gate};
use crate::session::is_bare_stop;
use cc_core::action::risk::Risk;
use cc_core::session::approve::without_wake;
use cc_core::session::{Answer, interpret};
use cc_core::workers::is_plain_answer;
use std::sync::Arc;

/// How a yes begins, whatever follows it.
const YES: &[&str] = &["yes", "yeah", "yep", "ok", "okay", "sure"];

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
        let words = self.without_name(heard);
        self.controls.get().is_some_and(|f| f(&words))
    }

    /// Whether `heard` is such a phrase that tells the app what to do ("do that
    /// here", "stop that download"), not an answer: he may have begun to speak
    /// before the question was asked. A stop alone is the caller's.
    pub(super) fn is_order(&self, heard: &str) -> bool {
        let words = self.without_name(heard);
        let answers = is_plain_answer(&words)
            || interpret(&words, Risk::Normal) == Answer::Run
            || words
                .split(|c: char| !c.is_alphanumeric())
                .find(|w| !w.is_empty())
                .is_some_and(|w| YES.contains(&w.to_lowercase().as_str()));
        !answers && !is_bare_stop(&words) && self.is_control(heard)
    }

    /// `said` without the wake phrase: at its start also misheard or clipped,
    /// elsewhere as it is ("Stop that, Juniper").
    pub(crate) fn without_name(&self, said: &str) -> String {
        match &self.wake_phrase {
            Some(phrase) => without_wake(&gate::strip_wake(said, phrase), phrase)
                .trim()
                .to_string(),
            None => said.trim().to_string(),
        }
    }
}
