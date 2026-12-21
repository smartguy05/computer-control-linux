//! One spoken approval: ask, listen, interpret, and ask again when the answer
//! calls for it (SPEC §4.1 steps 1–5).
//!
//! [`converse`], in order:
//! 1. Say the question ([`Question::text`]). If it could not be played the user
//!    did not hear it: [`Spoken::Unheard`], and nothing is listened for.
//! 2. Listen for [`Rules::window`]. A microphone or speech-recognition failure
//!    is [`Spoken::Unheard`]. Nothing said, an empty transcript or a Whisper
//!    silence artefact (`is_silence_artefact`) is no answer: say `WONT_DO`,
//!    Skip.
//! 3. Remove the wake word (`without_wake`, punctuation kept) and interpret the
//!    raw transcript with `interpret_for(t, risk, verbs)`:
//!    - Run → Run. Skip → say `WONT_DO`, Skip. Stop → Stop (the caller cancels
//!      the turn; nothing more is said here).
//!    - Repeat → say the last line again. Explain → say [`Question::explain`],
//!      then the question again. Neither uses up a retry, but together they are
//!      capped at [`MAX_REPEATS`]; one more is no answer (`WONT_DO`, Skip).
//!    - Unclear, when `needs_explicit_yes_for` (a bare "yes" at high risk) and
//!      the explicit question was not asked yet → say [`Question::explicit`]
//!      ("To be sure: should I buy it? Say 'yes, buy it'."), once. A second such
//!      answer is Skip (`WONT_DO`). This re-ask does not use up a retry.
//!    - Any other Unclear → say `NOT_CAUGHT` and the question again, up to
//!      [`Rules::retries`] times; then `WONT_DO`, Skip.
//!
//! Never Run on a timeout, an error or doubt.

use super::hearing::Hearing;
use cc_core::action::risk::Risk;
use cc_core::config::ControlConfig;
use cc_core::session::{Ask, Decision};
use std::time::Duration;

/// Most times one question is repeated or explained before it counts as no
/// answer.
pub const MAX_REPEATS: u32 = 3;

/// Everything said and checked for one approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// What is asked first (the step's `say` first, from `cc_core::session::question`).
    pub text: String,
    /// The one extra question at high risk after a bare yes
    /// (`question::explicit_question`); `None` at normal risk.
    pub explicit: Option<String>,
    /// Said for "why?" / "what will happen?" before asking again (read-only).
    pub explain: String,
    pub risk: Risk,
    /// The step's own words for `interpret_for` (`approve::step_verbs`).
    pub verbs: Vec<&'static str>,
}

impl Question {
    /// The question for a step: `question::review_question` when it was held
    /// for a reason, else `question::confirm_question`, both with the previous
    /// step (typed text is read back before a submit) and the step's risk.
    pub fn step(ask: &Ask<'_>) -> Self {
        let _ = ask;
        todo!("Question::step")
    }

    /// "Signal is hidden. Should I show it until we're done?" at normal risk;
    /// "yes, show it" is a yes.
    pub fn reveal(app: &str) -> Self {
        let _ = app;
        todo!("Question::reveal")
    }
}

/// How long to listen and how often to ask again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    /// `control.approve_window_ms`.
    pub window: Duration,
    /// `control.approve_retries`: how many times an unclear answer is asked again.
    pub retries: u32,
    /// The wake phrase, removed from answers ("Juniper, yes" → "yes").
    pub wake: Option<String>,
}

impl Rules {
    /// The window and retries from `control`; no wake phrase.
    pub fn from_config(control: &ControlConfig) -> Self {
        let _ = control;
        todo!("Rules::from_config")
    }
}

/// How a spoken approval ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spoken {
    /// The user answered, or did not answer in time (Skip).
    Answered(Decision),
    /// The question could not be asked or the answer not heard (no speaker,
    /// microphone or speech-recognition failure). Not a yes: under `voice` the
    /// step is skipped, under `both` the card decides.
    Unheard,
}

/// Ask `q` aloud through `hearing` and decide, as the module docs say.
pub async fn converse(hearing: &dyn Hearing, q: &Question, rules: &Rules) -> Spoken {
    let _ = (hearing, q, rules);
    todo!("approve::converse")
}
