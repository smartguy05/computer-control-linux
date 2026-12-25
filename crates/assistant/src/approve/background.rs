//! A spoken answer to the one background step waiting for approval (the session
//! interceptor: "yes" right after "Your background task is ready to go on…").
//! The same rules as a foreground question: `interpret_for` with that step's
//! risk and own words, so a high-risk background step needs "yes, buy it" too,
//! the "to be sure" question is asked once (a second bare yes is a no), and a
//! short reply that is clearly meant for the step but is not clear enough to
//! act on ("yes, delete it" to a payment, "yes?") is asked again, never passed
//! on as a new request.

use super::explain::explanation_about;
use cc_core::Action;
use cc_core::action::about::About;
use cc_core::action::risk::{Risk, risk_level};
use cc_core::session::approve::needs_explicit_yes_for;
use cc_core::session::question::{
    NOT_CAUGHT, background_review_question, background_review_reask, explicit_question,
    is_read_command,
};
use cc_core::session::{
    Answer, Decision, interpret, interpret_for, is_silence_artefact, step_verbs,
};

/// Longer lines are new requests, never answers ("don't open my email, open the
/// calendar" is not a no to the waiting step).
const MAX_ANSWER_WORDS: usize = 6;

/// What a submitted line means for the waiting background step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// It answers the step: Run, Skip, or Stop (its task is stopped).
    Answer(Decision),
    /// Not enough to decide but meant for the step: say this, and keep waiting
    /// (the question again after "pardon?" or an unclear yes, or the
    /// explanation and the question after "why?").
    AskAgain(String),
    /// A bare yes to a high-risk step: say this "to be sure" question
    /// (`explicit_question`) and keep waiting. Asked once per step: the next
    /// bare yes is Skip.
    ToBeSure(String),
    /// Not an answer: the line goes on as an ordinary request.
    NotAnAnswer,
}

/// What `text` (a transcript or typed line, wake word already removed) means for
/// the background step `action`, whose previous step was `previous`; `about`
/// says what it is for (its question is
/// `question::background_review_question`, and "what is it" / "why" says
/// [`About::full`] in the explanation). `sure_asked`: the "to be sure"
/// question was already asked for this step.
pub fn background_reply(
    text: &str,
    action: &Action,
    previous: Option<&Action>,
    about: &About,
    sure_asked: bool,
) -> Reply {
    let question = || background_review_question(action, previous, about);
    let words = text.split_whitespace().count();
    if words == 0 || words > MAX_ANSWER_WORDS || is_silence_artefact(text) {
        return Reply::NotAnAnswer;
    }
    // The command itself, only when he asks for it.
    if is_read_command(text)
        && let Some(command) = about.command()
    {
        return Reply::AskAgain(format!(
            "The command is: {command}. {}",
            background_review_reask(action, previous, about)
        ));
    }
    let risk = risk_level(action, previous);
    let verbs = step_verbs(action, previous);
    match interpret_for(text, risk, &verbs) {
        Answer::Run => Reply::Answer(Decision::Run),
        Answer::Skip => Reply::Answer(Decision::Skip),
        Answer::Stop => Reply::Answer(Decision::Stop),
        Answer::Repeat => Reply::AskAgain(question()),
        // All of it was just said: asked again without the offer to hear it.
        Answer::Explain => Reply::AskAgain(format!(
            "{} {}",
            explanation_about(action, previous, None, about),
            background_review_reask(action, previous, about)
        )),
        // A second bare yes: they never said what it does.
        Answer::Unclear if needs_explicit_yes_for(text, risk, &verbs) && sure_asked => {
            Reply::Answer(Decision::Skip)
        }
        Answer::Unclear if needs_explicit_yes_for(text, risk, &verbs) => {
            Reply::ToBeSure(explicit_question(action, previous))
        }
        Answer::Unclear if says_yes(text) => {
            Reply::AskAgain(format!("{NOT_CAUGHT} {}", question()))
        }
        Answer::Unclear => Reply::NotAnAnswer,
    }
}

/// A yes-word is in `text` ("yes, delete it", "yes?", "okay what"): it is
/// meant as an answer, even if it is not clear enough to act on.
fn says_yes(text: &str) -> bool {
    text.split_whitespace().any(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
        !w.is_empty() && interpret(w, Risk::Normal) == Answer::Run
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::session::question;

    use cc_core::action::about::about;

    fn step(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    /// The reply to `text` for `a` with no step before it.
    fn reply(text: &str, a: &Action, sure_asked: bool) -> Reply {
        background_reply(text, a, None, &about(a, None, None), sure_asked)
    }

    /// The question `a` is asked with.
    fn asked(a: &Action) -> String {
        question::background_review_question(a, None, &about(a, None, None))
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
            assert_eq!(reply(yes, &a, false), Reply::Answer(Decision::Run), "{yes}");
        }
        for no in ["no", "no, don't", "not yet", "yes... no wait"] {
            assert_eq!(reply(no, &a, false), Reply::Answer(Decision::Skip), "{no}");
        }
        assert_eq!(reply("stop", &a, false), Reply::Answer(Decision::Stop));
    }

    #[test]
    fn a_bare_yes_to_a_high_risk_step_is_asked_again_never_run() {
        let a = pay();
        for bare in ["yes", "yeah", "go ahead", "yes, continue"] {
            assert_eq!(
                reply(bare, &a, false),
                Reply::ToBeSure(question::explicit_question(&a, None)),
                "{bare}"
            );
            assert_eq!(
                reply(bare, &a, true),
                Reply::Answer(Decision::Skip),
                "a second bare yes is a no: {bare}"
            );
        }
        let verb = question::step_verb(&a, None);
        assert_eq!(
            reply(&format!("yes, {verb} it"), &a, true),
            Reply::Answer(Decision::Run)
        );
    }

    #[test]
    fn a_wrong_verb_or_a_question_is_never_a_yes() {
        let a = pay();
        for text in ["yes, delete it", "yes?", "yes, pay it?", "open my email"] {
            assert!(
                !matches!(reply(text, &a, false), Reply::Answer(Decision::Run)),
                "{text}"
            );
        }
        assert_eq!(reply("open my email", &send(), false), Reply::NotAnAnswer);
    }

    #[test]
    fn an_unclear_yes_is_asked_again_never_a_new_request() {
        let a = pay();
        let again = Reply::AskAgain(format!("{} {}", question::NOT_CAUGHT, asked(&a)));
        for text in ["yes, delete it", "yes?", "yes, pay it?", "Okay, what?"] {
            for sure_asked in [false, true] {
                assert_eq!(reply(text, &a, sure_asked), again, "{text}");
            }
        }
    }

    #[test]
    fn pardon_and_why_ask_again() {
        let a = send();
        assert_eq!(reply("pardon?", &a, false), Reply::AskAgain(asked(&a)));
        match reply("why", &a, false) {
            Reply::AskAgain(line) => {
                assert!(line.ends_with(&asked(&a)), "{line}")
            }
            other => panic!("why must explain: {other:?}"),
        }
    }

    #[test]
    fn silence_artefacts_are_not_answers() {
        for text in ["", "  ", "[BLANK_AUDIO]", "Thank you."] {
            assert_eq!(reply(text, &send(), false), Reply::NotAnAnswer, "{text:?}");
        }
    }

    fn typed(text: &str, message: &str) -> Action {
        Action {
            action: cc_core::ActionKind::Type,
            text: Some(text.into()),
            message: Some(message.into()),
            ..Action::default()
        }
    }

    #[test]
    fn what_is_it_reads_the_whole_text_then_asks_again() {
        use cc_core::action::about::Place;
        let letter = format!(
            "Dear Sam, {} love, Ann",
            "it was lovely to see you ".repeat(6)
        );
        let t = typed(&letter, "Type the reply");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ab = about(&enter, Some(&t), Some(Place::Site("mail.example".into())));
        let question = question::background_review_question(&enter, Some(&t), &ab);
        for words in ["what is it", "what does it say", "why"] {
            match background_reply(words, &enter, Some(&t), &ab, false) {
                Reply::AskAgain(line) => {
                    assert!(line.contains(&ab.full().unwrap()), "{words}: {line}");
                    let again = question::background_review_reask(&enter, Some(&t), &ab);
                    assert!(line.ends_with(&again), "{words}: {line}");
                }
                other => panic!("{words}: {other:?}"),
            }
        }
        assert_eq!(
            background_reply("pardon", &enter, Some(&t), &ab, false),
            Reply::AskAgain(question)
        );
    }

    #[test]
    fn what_is_it_uses_the_place_and_never_offers_it_again() {
        use cc_core::action::about::Place;
        let t = typed("rm -rf ~/old", "Type it");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ab = about(&enter, Some(&t), Some(Place::App("Terminal".into())));
        let Reply::AskAgain(line) = background_reply("what is it", &enter, Some(&t), &ab, false)
        else {
            panic!("what is it must explain");
        };
        assert!(line.contains("It will delete old."), "{line}");
        assert!(!line.contains("rm -rf"), "never read unasked: {line}");
        assert!(!line.contains("sending what I typed"), "{line}");
        // Only "read the command" reads it, then asks again.
        for words in [
            "read the command",
            "Read me the command.",
            "what's the command",
        ] {
            let Reply::AskAgain(line) = background_reply(words, &enter, Some(&t), &ab, false)
            else {
                panic!("{words}: must read it");
            };
            assert!(line.contains("rm -rf ~/old"), "{words}: {line}");
            assert!(
                line.ends_with(&question::background_review_reask(&enter, Some(&t), &ab)),
                "{line}"
            );
        }
        // Long text: read in full, then asked without the offer to hear it.
        let long = format!(
            "Dear Sam, {} love, Ann",
            "it was lovely to see you ".repeat(6)
        );
        let t = typed(&long, "Type the reply");
        let ab = about(&enter, Some(&t), None);
        assert!(
            question::background_review_question(&enter, Some(&t), &ab)
                .contains(question::OFFER_MORE)
        );
        let Reply::AskAgain(line) = background_reply("what is it", &enter, Some(&t), &ab, false)
        else {
            panic!("what is it must explain");
        };
        assert!(line.contains(&ab.full().unwrap()), "{line}");
        assert!(!line.contains(question::OFFER_MORE), "{line}");
    }

    #[test]
    fn what_is_it_never_reads_a_password() {
        let t = typed("s3cret-Pass", "Type the password");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ab = about(&enter, Some(&t), None);
        match background_reply("what is it", &enter, Some(&t), &ab, false) {
            Reply::AskAgain(line) => {
                assert!(!line.contains("s3cret"), "{line}");
                assert!(line.contains("a password"), "{line}");
            }
            other => panic!("{other:?}"),
        }
    }
}
