//! His natural ways to say "do it here" and "stop it" about a task the
//! assistant took to the background by itself (the owner's report, 2026-12-24:
//! "I told it to stop the background task but it didn't seem to acknowledge
//! it"). Whatever is not plainly one of these is a request like any other.

use super::redirect::{brings_here, calls_off, stops_the_background};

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

/// A stop and a "do it here" in one breath: it goes on, here.
#[test]
fn a_stop_before_do_it_here_brings_it_here() {
    let here = [
        "Stop, do it here.",
        "Cancel that and do it here instead.",
        "Stop doing that in the background and do it here.",
        "stop that download and do it on my screen",
        "Yeah, do that here instead.",
        "yes, do it here",
        "stop, show me that",
        "never mind the background, do it here",
    ];
    assert_eq!(wrong(&here, brings_here, true), [""; 0]);
    assert_eq!(wrong(&here, calls_off, false), [""; 0]);
    let neither = [
        "stop here",
        "stop that here",
        "stop doing it here",
        "cancel the download here",
        "stop the music and do it here",
        "stop, don't do it here",
        "stop that and do it here tomorrow",
        "stop and find a hotel near here",
    ];
    assert_eq!(wrong(&neither, brings_here, false), [""; 0]);
}

/// Speech to text splits the word or drops the article.
#[test]
fn the_background_is_known_however_it_is_written() {
    let here = [
        "Actually do that here instead of the back ground.",
        "Actually do that here instead of in background.",
        "Do it here, not in background.",
        "do that here in Chrome instead of the background",
        "do that in Chrome on my screen",
    ];
    assert_eq!(wrong(&here, brings_here, true), [""; 0]);
    assert!(stops_the_background("stop the back ground task", &[TASK]));
}

#[test]
fn a_stop_may_name_the_task_and_the_background() {
    let off = [
        "Stop the FreeBSD download in the background.",
        "Stop downloading the ISO in the background.",
        "Cancel the FreeBSD background task.",
        "stop the free BSD download",
    ];
    assert_eq!(wrong(&off, calls_off, true), [""; 0]);
    for said in [
        "Stop the task that's running in the background",
        "stop the background process",
        "Cancel the FreeBSD background task.",
        "stop downloading the ISO in the background",
    ] {
        assert!(stops_the_background(said, &[TASK]), "{said}");
    }
}

/// Speech to text and the model spell a name as one word or two.
#[test]
fn a_name_is_the_same_as_one_word_or_two() {
    let one = "Download the FreeBSD ISO";
    for said in ["cancel the free BSD download", "stop the FreeBSD download"] {
        assert!(calls_off(said, one), "{said}");
        assert!(calls_off(said, TASK), "{said}");
    }
}

/// What the task is about may be something else too: the music that plays.
#[test]
fn a_thing_the_task_is_about_is_not_the_task() {
    let music = "download the new Coldplay music";
    let flight = "find my flight confirmation";
    for (said, task) in [
        ("stop the music", music),
        ("cancel the music", music),
        ("stop the Coldplay music in the background", music),
        ("cancel the flight", flight),
        ("cancel my flight", flight),
        // Not what this one does.
        ("stop that download", flight),
        ("stop downloading", flight),
        ("cancel the search", music),
    ] {
        assert!(!calls_off(said, task), "{said}: {task}");
        assert!(!stops_the_background(said, &[task]), "{said}: {task}");
    }
    for (said, task) in [
        ("stop the music download", music),
        ("stop downloading the music", music),
        ("cancel the flight search", flight),
        ("stop that", flight),
        ("cancel the search", flight),
    ] {
        assert!(calls_off(said, task), "{said}: {task}");
    }
}

/// With several tasks only words for all of them end them all.
#[test]
fn one_of_several_background_tasks_is_not_all_of_them() {
    let flight = "find a flight to Denver";
    let both = [TASK, flight];
    for one in [
        "stop the background download",
        "stop the background downloads",
        "stop the background job",
        "stop the background task",
        "cancel the FreeBSD background task",
    ] {
        assert!(!stops_the_background(one, &both), "{one}");
    }
    for all in [
        "stop the background tasks",
        "cancel all the background jobs",
        "stop everything in the background",
        "stop what you're doing in the background",
    ] {
        assert!(stops_the_background(all, &both), "{all}");
    }
    assert!(stops_the_background(
        "stop the background download",
        &[TASK]
    ));
    assert!(!stops_the_background(
        "stop the background download",
        &[flight]
    ));
}
