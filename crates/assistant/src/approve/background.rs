//! A spoken answer to the one background step waiting for approval (the session
//! interceptor: "yes" right after "Your background task is ready to go on…").
//! The same rules as a foreground question: `interpret_for` with that step's
//! risk and own words, so a high-risk background step needs "yes, buy it" too.

use cc_core::Action;
use cc_core::session::Decision;

/// What a submitted line means for the waiting background step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// It answers the step: Run, Skip, or Stop (its task is stopped).
    Answer(Decision),
    /// Not enough to decide but meant for the step: say this, and keep waiting
    /// (the explicit re-ask after a bare yes at high risk, the question again
    /// after "pardon?", or the explanation and the question after "why?").
    AskAgain(String),
    /// Not an answer: the line goes on as an ordinary request.
    NotAnAnswer,
}

/// What `text` (a transcript or typed line, wake word already removed) means for
/// the background step `action`, whose previous step was `previous`.
pub fn background_reply(text: &str, action: &Action, previous: Option<&Action>) -> Reply {
    let _ = (text, action, previous);
    todo!("approve::background_reply")
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::session::question;

    fn step(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    fn send() -> Action {
        step(r#"{"action":"click","x":0.5,"y":0.5,"message":"Send the message","review":true}"#)
    }

    fn pay() -> Action {
        step(r#"{"action":"click","x":0.5,"y":0.5,"message":"Pay £20 to Tesco","review":true}"#)
    }

    #[test]
    fn yes_and_no_answer_an_ordinary_step() {
        let a = send();
        for yes in ["yes", "Yes.", "okay", "go ahead", "yes, send it"] {
            assert_eq!(
                background_reply(yes, &a, None),
                Reply::Answer(Decision::Run),
                "{yes}"
            );
        }
        for no in ["no", "no, don't", "not yet", "yes... no wait"] {
            assert_eq!(
                background_reply(no, &a, None),
                Reply::Answer(Decision::Skip),
                "{no}"
            );
        }
        assert_eq!(
            background_reply("stop", &a, None),
            Reply::Answer(Decision::Stop)
        );
    }

    #[test]
    fn a_bare_yes_to_a_high_risk_step_is_asked_again_never_run() {
        let a = pay();
        for bare in ["yes", "yeah", "go ahead", "yes, continue"] {
            assert_eq!(
                background_reply(bare, &a, None),
                Reply::AskAgain(question::explicit_question(&a, None)),
                "{bare}"
            );
        }
        let verb = question::step_verb(&a, None);
        assert_eq!(
            background_reply(&format!("yes, {verb} it"), &a, None),
            Reply::Answer(Decision::Run)
        );
    }

    #[test]
    fn a_wrong_verb_or_a_question_is_never_a_yes() {
        let a = pay();
        for text in ["yes, delete it", "yes?", "yes, pay it?", "open my email"] {
            assert!(
                !matches!(
                    background_reply(text, &a, None),
                    Reply::Answer(Decision::Run)
                ),
                "{text}"
            );
        }
        assert_eq!(
            background_reply("open my email", &send(), None),
            Reply::NotAnAnswer
        );
    }

    #[test]
    fn pardon_and_why_ask_again() {
        let a = send();
        assert_eq!(
            background_reply("pardon?", &a, None),
            Reply::AskAgain(question::background_question(&a))
        );
        match background_reply("why", &a, None) {
            Reply::AskAgain(line) => {
                assert!(line.ends_with(&question::background_question(&a)), "{line}")
            }
            other => panic!("why must explain: {other:?}"),
        }
    }

    #[test]
    fn silence_artefacts_are_not_answers() {
        for text in ["", "  ", "[BLANK_AUDIO]", "Thank you."] {
            assert_eq!(
                background_reply(text, &send(), None),
                Reply::NotAnAnswer,
                "{text:?}"
            );
        }
    }
}
