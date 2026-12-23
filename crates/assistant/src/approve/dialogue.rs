//! One spoken approval: ask, listen, interpret, and ask again when the answer
//! calls for it (SPEC §4.1 steps 1–5).
//!
//! [`converse`], in order:
//! 1. Say the question ([`Question::text`]). If it could not be played (or not
//!    all of it) the user did not hear it: [`Spoken::Unheard`], and nothing is
//!    listened for. If the user cut it off (the wake word), it is asked again,
//!    like a Repeat.
//! 2. Listen for [`Rules::window`], with the [`Floor`] open (the hands-free
//!    loop yields the microphone). A microphone or speech-recognition failure
//!    is [`Spoken::Unheard`]. Nothing said, an empty transcript or a Whisper
//!    silence artefact (`is_silence_artefact`) is no answer: say `WONT_DO`,
//!    Skip.
//! 3. Remove the wake word (`without_wake`, punctuation kept) and interpret the
//!    raw transcript with `interpret_for(t, risk, verbs)`:
//!    - Run → Run. Skip → say `WONT_DO`, Skip. Stop → Stop (the caller cancels
//!      the turn; nothing more is said here).
//!    - Repeat → say the last line again. Explain → say [`Question::explain`],
//!      then the question again. "Read the command" (`is_read_command`, for a
//!      step with a [`Question::command`]) → say the command, then the
//!      question again. None uses up a retry, but together they are capped at
//!      [`MAX_REPEATS`]; one more is no answer (`WONT_DO`, Skip).
//!    - Unclear, when `needs_explicit_yes_for` (a bare "yes" at high risk) and
//!      the explicit question was not asked yet → say [`Question::explicit`]
//!      ("To be sure: should I buy it? Say 'yes, buy it'."), once. A second such
//!      answer is Skip (`WONT_DO`). This re-ask does not use up a retry.
//!    - Any other Unclear → say `NOT_CAUGHT` and the question again, up to
//!      [`Rules::retries`] times; then `WONT_DO`, Skip.
//!
//! Never Run on a timeout, an error or doubt.

use super::explain::explanation;
use super::floor::Floor;
use super::hearing::{Heard, Hearing, Played};
use cc_core::Action;
use cc_core::action::risk::Risk;
use cc_core::config::ControlConfig;
use cc_core::report::refuses_sending;
use cc_core::session::approve::{needs_explicit_yes_for, without_wake};
use cc_core::session::question::{self, NOT_CAUGHT, WONT_DO, is_read_command};
use cc_core::session::{Answer, Ask, Decision, interpret_for, is_silence_artefact, step_verbs};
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
    /// A no that refuses sending at all ("no, don't send anything",
    /// `cc_core::report::refuses_sending`) ends it like a stop (a report's
    /// picture question: the whole report is taken back).
    pub refusal_stops: bool,
    /// The command a step's Enter runs (`About::command`): read out only
    /// when he says "read the command" (the explanation offers it).
    pub command: Option<String>,
}

impl Question {
    /// The question for a step: `question::review_question` when it was held
    /// for a reason, else `question::confirm_question`, both with the previous
    /// step (typed text is read back before a submit) and the step's risk.
    pub fn step(ask: &Ask<'_>) -> Self {
        let (action, previous) = (ask.action, ask.previous);
        let text = match ask.reason {
            Some(reason) => question::review_question(action, previous, reason, ask.risk),
            None => question::confirm_question(action, previous, ask.risk),
        };
        Self {
            text,
            explicit: (ask.risk == Risk::High)
                .then(|| question::explicit_question(action, previous)),
            explain: explanation(action, previous, ask.reason),
            risk: ask.risk,
            verbs: step_verbs(action, previous),
            refusal_stops: false,
            command: cc_core::action::about::about(action, previous, None).command(),
        }
    }

    /// "Signal is hidden. Should I show it until we're done?" at normal risk;
    /// "yes, show it" is a yes.
    pub fn reveal(app: &str) -> Self {
        // The neutral words ("continue", "confirm", "approve"), and "show".
        let mut verbs = step_verbs(&Action::default(), None);
        verbs.push("show");
        Self {
            text: question::reveal_question(app),
            explicit: None,
            explain: format!(
                "You have hidden {app} from me. If you say yes, I can see and use it until \
                 this request is done, then it is hidden again. I haven't shown it yet."
            ),
            risk: Risk::Normal,
            verbs,
            refusal_stops: false,
            command: None,
        }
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
        Self {
            window: Duration::from_millis(control.approve_window_ms),
            retries: control.approve_retries,
            wake: None,
        }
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

/// Ask `q` aloud through `hearing` and decide, as the module docs say. `floor`
/// is held open while it listens (not while it speaks, so the wake word can
/// still cut the question off).
pub async fn converse(hearing: &dyn Hearing, q: &Question, rules: &Rules, floor: &Floor) -> Spoken {
    converse_with(hearing, q, rules, floor, WONT_DO).await
}

/// [`converse`], saying `declined` instead of `WONT_DO` when the answer is no
/// (a report's picture question: "Okay, just the note then.").
pub async fn converse_with(
    hearing: &dyn Hearing,
    q: &Question,
    rules: &Rules,
    floor: &Floor,
    declined: &str,
) -> Spoken {
    let mut line = q.text.clone();
    let (mut retries, mut repeats, mut explicit_asked) = (0, 0, false);
    loop {
        match hearing.say(&line).await {
            Played::Whole => {}
            Played::Cut => {
                // Cut off (the wake word): they did not hear it all. Ask again,
                // as for "pardon?"; whatever they said goes to the interceptor.
                tracing::info!("spoken approval: the question was cut off");
                repeats += 1;
                if repeats > MAX_REPEATS {
                    return skip(hearing, declined).await;
                }
                continue;
            }
            Played::Unplayed => {
                tracing::warn!("spoken approval: the question could not be played");
                return Spoken::Unheard;
            }
        }
        let heard = {
            let _open = floor.open();
            hearing.listen(rules.window).await
        };
        let raw = match heard {
            Heard::Said(t) => t,
            Heard::Nothing => {
                tracing::info!("spoken approval: no answer in time");
                return skip(hearing, declined).await;
            }
            Heard::Failed(e) => {
                tracing::warn!("spoken approval: could not hear the answer: {e}");
                return Spoken::Unheard;
            }
        };
        // The raw transcript, punctuation kept: "yes?" is a question, not a yes.
        let said = match &rules.wake {
            Some(phrase) => without_wake(&raw, phrase),
            None => raw,
        };
        if said.trim().is_empty() || is_silence_artefact(&said) {
            tracing::info!("spoken approval: only silence was heard");
            return skip(hearing, declined).await;
        }
        // Before the answer is read: "send nothing" holds a yes-word.
        if q.refusal_stops && refuses_sending(&said) {
            tracing::info!("spoken approval: sending refused");
            return Spoken::Answered(Decision::Stop);
        }
        // The command itself, only when he asks for it (the explanation
        // offers it), then the question again.
        if let Some(command) = q.command.as_ref().filter(|_| is_read_command(&said)) {
            repeats += 1;
            if repeats > MAX_REPEATS {
                return skip(hearing, declined).await;
            }
            line = format!("The command is: {command}. {}", q.text);
            continue;
        }
        let answer = interpret_for(&said, q.risk, &q.verbs);
        tracing::info!("spoken approval: {answer:?}");
        match answer {
            Answer::Run => return Spoken::Answered(Decision::Run),
            Answer::Stop => return Spoken::Answered(Decision::Stop),
            Answer::Skip => return skip(hearing, declined).await,
            Answer::Repeat | Answer::Explain => {
                repeats += 1;
                if repeats > MAX_REPEATS {
                    return skip(hearing, declined).await;
                }
                if answer == Answer::Explain {
                    line = format!("{} {}", q.explain, q.text);
                }
            }
            Answer::Unclear => {
                let bare_yes = needs_explicit_yes_for(&said, q.risk, &q.verbs);
                match &q.explicit {
                    Some(explicit) if bare_yes && !explicit_asked => {
                        explicit_asked = true;
                        line = explicit.clone();
                    }
                    // A second bare yes: they never said what it does.
                    _ if bare_yes => return skip(hearing, declined).await,
                    _ => {
                        retries += 1;
                        if retries > rules.retries {
                            return skip(hearing, declined).await;
                        }
                        line = format!("{NOT_CAUGHT} {}", q.text);
                    }
                }
            }
        }
    }
}

/// Say `declined` (`WONT_DO`) and skip the step.
async fn skip(hearing: &dyn Hearing, declined: &str) -> Spoken {
    hearing.say(declined).await;
    Spoken::Answered(Decision::Skip)
}
