//! Table tests for [`super::interpret`] (SPEC §4.6). Each table is one rule.

use super::{
    Answer, interpret, interpret_for, needs_explicit_yes, needs_explicit_yes_for, without_wake,
};
use crate::action::risk::Risk;

fn check(level: Risk, want: Answer, cases: &[&str]) {
    for t in cases {
        assert_eq!(interpret(t, level), want, "{t:?} at {level:?}");
    }
}

/// As [`check`], for a step whose action words are `verbs`.
fn check_for(level: Risk, verbs: &[&str], want: Answer, cases: &[&str]) {
    for t in cases {
        assert_eq!(
            interpret_for(t, level, verbs),
            want,
            "{t:?} at {level:?} for {verbs:?}"
        );
    }
}

fn both(want: Answer, cases: &[&str]) {
    check(Risk::Normal, want, cases);
    check(Risk::High, want, cases);
}

#[test]
fn yes_words_run_a_normal_step() {
    check(
        Risk::Normal,
        Answer::Run,
        &[
            "yes",
            "Yes.",
            "YES!",
            "  yes  ",
            "yeah",
            "yep",
            "sure",
            "okay",
            "OK",
            "ok.",
            "go ahead",
            "do it",
            "please do",
            "that's right",
            "that’s right",
            "that is right",
            "yes please",
            "go on",
            "yes yes",
            "okay okay",
        ],
    );
    // An action word counts when it is the step's own, and a noun when the
    // step names it.
    check_for(
        Risk::Normal,
        &["send", "email"],
        Answer::Run,
        &["send it", "yes, send the email"],
    );
}

#[test]
fn filler_is_ignored() {
    check(
        Risk::Normal,
        Answer::Run,
        &[
            "um yes",
            "uh, yeah",
            "er, okay",
            "well, yes",
            "um, yes, please",
        ],
    );
    // Filler alone is not an answer.
    both(Answer::Unclear, &["um", "uh", "please", "well", "um, uh"]);
}

#[test]
fn no_words_skip() {
    both(
        Answer::Skip,
        &[
            "no",
            "No.",
            "No!",
            "nope",
            "nah",
            "no thanks",
            "not now",
            "not that",
            "don't",
            "dont",
            "do not",
            "don’t",
            "don't do that",
            "skip",
            "skip it",
            "wait",
            "hold on",
            "hang on",
        ],
    );
}

#[test]
fn a_no_word_always_wins() {
    both(
        Answer::Skip,
        &[
            "yes... no wait",
            "yes, no, wait",
            "don't send it",
            "no, yes",
            "yes but not yet",
            "yeah no",
            "no yeah",
            "sure, don't",
            "I don't think so",
            "yes, don't buy it",
            "what? no",
            "why not",
            "sorry, no",
        ],
    );
}

#[test]
fn hesitation_is_not_yes() {
    // Uncertain words are a no, never a yes.
    both(
        Answer::Skip,
        &[
            "not sure",
            "maybe",
            "I guess",
            "I guess so",
            "perhaps",
            "probably",
            "yes I think so",
            "yes but",
        ],
    );
}

#[test]
fn colloquial_yes_with_a_no_word_is_skip() {
    // "No problem" often means yes, but a no-word wins: he hears "Okay, I won't do
    // that." and can ask again. A wrong no is cheap; a wrong yes is not.
    both(Answer::Skip, &["no problem", "no worries", "no, go ahead"]);
}

#[test]
fn stop_words_beat_everything() {
    both(
        Answer::Stop,
        &[
            "stop",
            "Stop!",
            "cancel",
            "cancel that",
            "never mind",
            "forget it",
            "quit",
            "yes stop",
            "ok stop",
            "no stop",
            "yes, buy it. Stop!",
            "um, cancel",
        ],
    );
}

#[test]
fn repeat_asks_again() {
    both(
        Answer::Repeat,
        &[
            "what",
            "what?",
            "What?",
            "pardon",
            "pardon?",
            "sorry?",
            "say that again",
            "repeat",
            "repeat that",
            "again",
            "come again",
            "what was that",
        ],
    );
}

#[test]
fn explain_asks_what_it_means() {
    both(
        Answer::Explain,
        &[
            "what does that mean",
            "what does that mean?",
            "why",
            "why?",
            "what's on the screen",
            "what is on the screen",
            "which one",
            "which one?",
            "what will happen",
            "what do you mean",
        ],
    );
}

#[test]
fn noise_and_other_speech_are_unclear() {
    both(
        Answer::Unclear,
        &[
            "",
            "   ",
            "...",
            "[BLANK_AUDIO]",
            "(music)",
            "the weather is nice",
            "what a lovely day it is outside today",
            "and then he said yes to the dress on channel four",
            "yes I mean the thing is that we were going to the shops on Sunday",
            "turn the volume up",
        ],
    );
}

#[test]
fn things_that_sound_like_yes_are_not_run() {
    both(
        Answer::Unclear,
        &[
            // A question back, not an answer.
            "yes?",
            "send it?",
            "okay?",
            "yesterday",
            // Neither yes nor (by accident) no.
            "I know",
            "know",
            "right",
            "yes sir, the dog",
        ],
    );
}

#[test]
fn high_risk_needs_yes_plus_the_action_word() {
    for (verb, t) in [
        ("send", "yes, send it"),
        ("send", "yeah send it"),
        ("buy", "yes, buy it"),
        ("buy", "Yes, buy it."),
        ("buy", "okay, buy it"),
        ("pay", "yes go ahead and pay"),
        ("pay", "yes, pay it"),
        ("delete", "yes, delete it"),
        ("install", "yes, install it"),
        ("buy", "um, yes, buy it"),
    ] {
        check_for(Risk::High, &[verb], Answer::Run, &[t]);
    }
}

#[test]
fn a_bare_yes_at_high_risk_gets_one_more_question() {
    let verbs = &["buy", "send"];
    let bare = [
        "yes",
        "yeah",
        "ok",
        "sure",
        "yes please",
        "go ahead",
        "yes go ahead",
        "do it",
        "yes do it",
        "send it",
        "buy it",
        "that's right",
    ];
    check_for(Risk::High, verbs, Answer::Unclear, &bare);
    for t in bare {
        assert!(needs_explicit_yes_for(t, Risk::High, verbs), "{t:?}");
        // The same words run a normal step, and never need the extra question.
        assert_eq!(interpret_for(t, Risk::Normal, verbs), Answer::Run, "{t:?}");
        assert!(!needs_explicit_yes_for(t, Risk::Normal, verbs), "{t:?}");
    }
    // Without the step, a bare yes still gets the extra question.
    assert!(needs_explicit_yes("yeah", Risk::High));
}

#[test]
fn only_a_clear_yes_needs_the_extra_question() {
    for t in [
        "no",
        "stop",
        "what",
        "why",
        "the weather is nice",
        "",
        "yes?",
        "yes, buy it",
        "maybe yes",
        "yes but not yet",
    ] {
        assert!(!needs_explicit_yes(t, Risk::High), "{t:?}");
    }
}

#[test]
fn the_wake_word_is_removed_by_the_caller() {
    let heard = |t: &str| without_wake(t, "juniper");
    assert_eq!(interpret(&heard("Juniper, yes"), Risk::Normal), Answer::Run);
    assert_eq!(interpret(&heard("yes, Juniper"), Risk::Normal), Answer::Run);
    assert_eq!(
        interpret(&heard("Juniper stop"), Risk::Normal),
        Answer::Stop
    );
    assert_eq!(interpret(&heard("Juniper, no"), Risk::Normal), Answer::Skip);
    assert_eq!(
        interpret_for(&heard("yes, Juniper, buy it"), Risk::High, &["buy"]),
        Answer::Run
    );
    assert_eq!(interpret(&heard("Juniper"), Risk::Normal), Answer::Unclear);
    // Without removal the wake word is an unknown word, so the answer is unclear.
    assert_eq!(interpret("Juniper, yes", Risk::Normal), Answer::Unclear);
    // Two-word phrases, any case and punctuation.
    let hey = |t: &str| without_wake(t, "Hey Juniper");
    assert_eq!(
        interpret(&hey("hey, juniper: yes"), Risk::Normal),
        Answer::Run
    );
    // A lone "hey" is not the phrase, so it stays (and is not an answer word).
    assert_eq!(interpret(&hey("hey yes"), Risk::Normal), Answer::Unclear);
    // An empty phrase changes nothing.
    assert_eq!(without_wake("yes", ""), "yes");
}

#[test]
fn level_does_not_change_no_stop_repeat_or_explain() {
    for t in ["no", "stop", "what", "why", "don't buy it"] {
        assert_eq!(
            interpret(t, Risk::Normal),
            interpret(t, Risk::High),
            "{t:?}"
        );
    }
}

#[test]
fn putting_it_off_is_a_no() {
    both(
        Answer::Skip,
        &[
            "do it later",
            "send it tomorrow",
            "yes, send the money tomorrow",
            "not yet",
            "hmm",
            "hmm, yes",
            "never",
            "actually no",
        ],
    );
}

#[test]
fn glue_and_folded_spellings() {
    check(
        Risk::Normal,
        Answer::Run,
        &[
            "alright",
            "all right",
            "yes thank you",
            "yes, thanks",
            "of course",
        ],
    );
    both(Answer::Unclear, &["thank you", "thanks", "and then", "now"]);
    both(Answer::Stop, &["nevermind", "Never mind."]);
}

#[test]
fn long_or_questioning_answers_are_not_run() {
    let long = vec!["yes"; super::MAX_WORDS + 1].join(" ");
    both(Answer::Unclear, &[long.as_str()]);
    let heard = without_wake("Juniper, yes?", "juniper");
    assert_eq!(heard, " , yes?");
    both(Answer::Unclear, &[heard.as_str()]);
}
