//! His natural ways to say "do it here" and "stop it" about a task the
//! assistant took to the background by itself (the owner's report, 2026-12-24:
//! "I told it to stop the background task but it didn't seem to acknowledge
//! it"). Whatever is not plainly one of these is a request like any other.

use super::redirect::{brings_here, calls_off};

const TASK: &str = "download the free BSD ISO";

fn wrong(texts: &[&str], says: fn(&str, &str) -> bool, want: bool) -> Vec<String> {
    texts
        .iter()
        .filter(|t| says(t, TASK) != want)
        .map(|t| t.to_string())
        .collect()
}

#[test]
fn his_sentence_brings_the_task_here() {
    let said = "Actually do that here instead of the background.";
    assert!(brings_here(said, TASK));
    assert!(!calls_off(said, TASK), "it goes on, here");
}

#[test]
fn natural_forms_bring_it_here() {
    let missed = wrong(
        &[
            "do that here instead of in the background",
            "do it here, not in the background",
            "actually, do it on my screen instead of the background",
            "no wait, do it in front of me",
            "hold on, do that here",
            "never mind that, just do it here",
            "sorry, can you please do that here instead",
            "could you do this on my screen please",
            "bring it here",
            "bring that to my screen",
            "move it to my screen",
            "please just bring it here so I can watch",
            "show me that",
            "no, show me that here",
            "don't do that in the background",
            "I don't want it in the background",
            "not in the background please, do it here",
            "I'd rather you did it here",
            "I want you to do that here",
            "do it here because I want to see it",
            "do that here so I can see what you're doing",
            "download it here instead of the background",
            "download the ISO here instead",
        ],
        brings_here,
        true,
    );
    assert!(missed.is_empty(), "not caught: {missed:#?}");
}

#[test]
fn other_requests_questions_and_reports_bring_nothing_here() {
    let caught = wrong(
        &[
            "download it here: https://example.com/x.iso",
            "download the manual here",
            "do that here tomorrow",
            "do that here and email it to Bob",
            "show me the weather",
            "show me that page about cats",
            "bring up my email",
            "open Chrome here",
            "is it better to do it here instead of the background?",
            "why don't you do that here?",
            "did you do that here?",
            "should I do it here?",
            "he said do it here",
            "the page says to do it here",
            "tell Bob to do it here",
            "type do it here",
            "don't do it here",
            "don't bring it here",
            "do it in the background instead of here",
            "do it in the background, not on my screen",
            "what is in front of me",
            "change the background instead",
        ],
        brings_here,
        false,
    );
    assert!(caught.is_empty(), "taken for the command: {caught:#?}");
}

/// The ones that name the background task work at any time and are
/// `cc_assistant::background::is_stop_background`'s.
#[test]
fn natural_forms_call_it_off() {
    let missed = wrong(
        &[
            "stop that",
            "stop doing that",
            "stop that download",
            "actually, stop that download please",
            "hold on, stop",
            "wait, stop doing that",
            "cancel that",
            "can you cancel that please",
            "could you just stop it",
            "please cancel the download",
            "sorry, cancel that download",
            "forget it",
            "forget that",
            "forget the download",
            "never mind that",
            "never mind the download",
            "don't bother",
            "don't bother with that",
            "don't do that",
            "abort",
            "abort that",
            "abort the download",
            "I want you to stop that",
            "stop it, I don't need it anymore",
            "cancel that, I changed my mind",
            "never mind, I already have it",
        ],
        calls_off,
        true,
    );
    assert!(missed.is_empty(), "not caught: {missed:#?}");
}

#[test]
fn other_requests_questions_and_reports_call_nothing_off() {
    let caught = wrong(
        &[
            "stop the music",
            "stop the timer",
            "cancel my subscription",
            "cancel that meeting",
            "abort the shutdown",
            "forget my name",
            "never mind that, open my email",
            "stop that and open my email",
            "never mind the 32-bit one, get the 64-bit one",
            "did you stop that?",
            "why did you stop?",
            "how do I cancel that?",
            "should I cancel that?",
            "what happens if I cancel that",
            "he said stop",
            "the page says cancel that",
            "tell Bob to stop that",
            "type stop",
            "don't stop",
            "don't stop that",
            "don't cancel the download",
            "don't forget it",
            "never stop",
            "stop when it is done",
            "stop at the first result",
        ],
        calls_off,
        false,
    );
    assert!(caught.is_empty(), "taken for the command: {caught:#?}");
}

/// A word that only looks like part of the grammar changes the sentence.
#[test]
fn near_misses_are_requests() {
    let caught = wrong(
        &[
            "can I do it here?",
            "is that here?",
            "do you want it here",
            "so I can see it",
            "do it here so I can see it and email it to Bob",
            "it's here",
            "instead of what",
            "I want this one",
        ],
        brings_here,
        false,
    );
    assert!(caught.is_empty(), "taken for the command: {caught:#?}");
    let caught = wrong(
        &[
            "no, do it",
            "no, I already have the 32-bit one",
            "please don't ever stop it",
            "stop that because it is slow and open my email",
            "wait",
            "I changed my mind",
        ],
        calls_off,
        false,
    );
    assert!(caught.is_empty(), "taken for the command: {caught:#?}");
}

#[test]
fn more_ways_he_may_say_it() {
    let here = [
        "let's do that here instead",
        "put it on my screen",
        "do that on this screen",
        "do it in front of me instead of in the background",
    ];
    assert_eq!(wrong(&here, brings_here, true), [""; 0]);
    let off = [
        "do not do that",
        "don't worry about it",
        "stop that please, it's not needed",
        "stop downloading",
        "you can stop now",
        "don't bother downloading it",
    ];
    assert_eq!(wrong(&off, calls_off, true), [""; 0]);
    let neither = ["do not stop that", "I said stop", "stop here"];
    assert_eq!(wrong(&neither, calls_off, false), [""; 0]);
}
