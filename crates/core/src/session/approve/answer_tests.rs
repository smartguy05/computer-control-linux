//! Tests for the second review of [`super::interpret_for`]: sounds kept apart by
//! punctuation, answers that trail off, symbols, objects the step does not
//! name, asking to hear the question again and more everyday answers.

use super::{Answer, interpret_for};
use crate::action::risk::Risk;

const SEND: &[&str] = &["approve", "confirm", "continue", "send"];
const BUY: &[&str] = &[
    "approve", "buy", "confirm", "continue", "order", "pay", "purchase",
];

fn all(level: Risk, verbs: &[&str], want: Answer, answers: &[&str]) {
    for t in answers {
        assert_eq!(
            interpret_for(t, level, verbs),
            want,
            "{t:?} at {level:?} for {verbs:?}"
        );
    }
}

fn not_run(level: Risk, verbs: &[&str], answers: &[&str]) {
    for t in answers {
        assert_ne!(
            interpret_for(t, level, verbs),
            Answer::Run,
            "{t:?} at {level:?} for {verbs:?}"
        );
    }
}

#[test]
fn sounds_kept_apart_by_punctuation_are_not_a_yes() {
    not_run(
        Risk::Normal,
        SEND,
        &[
            "Mmm... hmm.",
            "Hm, hmm.",
            "mm. hmm",
            "Uh... huh",
            "Uh, huh.",
            "er... uh... huh",
            "hm hmm",
            "uh,huh",
        ],
    );
    // "hm" is hesitation, as "hmm" is.
    all(
        Risk::Normal,
        SEND,
        Answer::Skip,
        &["hm", "Hm, hmm.", "hmm, hmm"],
    );
    // Written as one sound, or with a single space or hyphen, it is a yes.
    all(
        Risk::Normal,
        SEND,
        Answer::Run,
        &["mm hmm", "mm-hmm", "uh huh", "Uh-huh.", "mhm"],
    );
}

#[test]
fn an_answer_that_trails_off_is_not_a_yes() {
    not_run(
        Risk::Normal,
        SEND,
        &[
            "yes, um",
            "yes uhh",
            "yes oh",
            "yes, um...",
            "okay, er",
            "yes well",
            "send it, uh",
        ],
    );
    // Filler before or inside the answer is fine.
    all(
        Risk::Normal,
        SEND,
        Answer::Run,
        &["um, yes", "yes, um, send it", "well, okay"],
    );
}

#[test]
fn other_question_marks_and_symbols_are_never_run() {
    for (level, verbs) in [(Risk::High, BUY), (Risk::Normal, SEND)] {
        let verb = if level == Risk::High { "buy" } else { "send" };
        let cases: Vec<String> = [
            "\u{061f}", "\u{2e2e}", "\u{037e}", " ❌", " 👎", " 🚫", " ✋", "\u{2753}", " &",
        ]
        .iter()
        .map(|end| format!("yes {verb} it{end}"))
        .collect();
        let cases: Vec<&str> = cases.iter().map(String::as_str).collect();
        not_run(level, verbs, &cases);
    }
    // Ordinary sentence punctuation is fine.
    all(
        Risk::High,
        BUY,
        Answer::Run,
        &[
            "Yes, buy it.",
            "yes - buy it!",
            "\"Yes, buy it.\"",
            "yes; buy it",
        ],
    );
}

#[test]
fn an_object_the_step_does_not_name_is_not_a_yes() {
    // A Normal "Click Send" reply step: nothing in it is about photos or money.
    not_run(
        Risk::Normal,
        SEND,
        &[
            "yes send my photos",
            "send the photos",
            "yes send the money",
            "yes, send the payment",
            "send the email",
        ],
    );
    // When the step names the thing, the user may name it too.
    let with_email = ["approve", "confirm", "continue", "email", "send"];
    all(
        Risk::Normal,
        &with_email,
        Answer::Run,
        &["yes, send the email", "send my email"],
    );
    not_run(Risk::Normal, &with_email, &["send the photos"]);
}

#[test]
fn asking_to_hear_it_again_is_repeat_even_with_a_negation() {
    for level in [Risk::Normal, Risk::High] {
        all(
            level,
            SEND,
            Answer::Repeat,
            &[
                "I didn't catch that",
                "Sorry, I didn't catch that.",
                "I didn't hear you",
                "I didn't hear that",
                "I didn't get that",
                "I can't hear you",
                "say again",
                "say that again please",
            ],
        );
    }
    // Still a no when it is not only a request to hear it again.
    all(
        Risk::Normal,
        SEND,
        Answer::Skip,
        &["I didn't ask for that", "no, say again"],
    );
}

#[test]
fn more_everyday_yes_answers_run_a_normal_step() {
    all(
        Risk::Normal,
        SEND,
        Answer::Run,
        &[
            "yes go",
            "okay go",
            "yes ma'am",
            "aye",
            "yes indeed",
            "you bet",
            "by all means",
            "sounds good to me",
            "fine by me",
            "that works",
            "that works for me",
            "okey dokey",
            "okey-dokey",
            "alrighty",
        ],
    );
    // A bare "go" may be a misheard "no"; "right" may be "yeah, right".
    not_run(
        Risk::Normal,
        SEND,
        &["go", "right", "yes right", "yeah right"],
    );
    // At High these still need the step's own verb.
    not_run(
        Risk::High,
        BUY,
        &["aye", "you bet", "by all means", "yes go"],
    );
    all(
        Risk::High,
        BUY,
        Answer::Run,
        &["aye, buy it", "yes indeed, buy it"],
    );
}

#[test]
fn more_everyday_stop_and_wait_answers() {
    for level in [Risk::Normal, Risk::High] {
        all(
            level,
            SEND,
            Answer::Stop,
            &[
                "halt",
                "that's enough",
                "enough",
                "Enough!",
                "that is enough",
            ],
        );
        all(
            level,
            SEND,
            Answer::Skip,
            &[
                "one moment",
                "just a second",
                "one second",
                "just a minute",
                "a moment please",
                "one sec",
                "give me a second",
                "yes, one moment",
                "why not",
            ],
        );
    }
    // "enough" inside other speech is not a stop, nor a yes.
    assert_eq!(
        interpret_for("good enough", Risk::Normal, SEND),
        Answer::Unclear
    );
}
