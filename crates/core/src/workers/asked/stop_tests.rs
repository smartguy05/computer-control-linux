//! Which of his words let the assistant he talks to stop a background task
//! (`Asked::asks_to_stop`). In doubt none: then he is told how to.

use super::tests::now;
use super::*;
use crate::workers::HANDED_BASE;

const TASK: &str = "download the free BSD ISO";

fn stops(said: &str) -> bool {
    Asked::new(0, said, &[], &[]).asks_to_stop(TASK, &[])
}

#[test]
fn his_words_to_stop_or_cancel_it_do() {
    let missed: Vec<&str> = [
        "stop the background task",
        "please cancel the background download",
        "stop that download",
        "cancel the FreeBSD download",
        "cancel that",
        "stop it",
        "could you stop the download please",
        "abort the download",
        "never mind the ISO",
        "I don't need the ISO any more, cancel it",
        "open my email and stop the background task",
        "Actually do that here instead of the background.",
    ]
    .into_iter()
    .filter(|w| !stops(w))
    .collect();
    assert!(missed.is_empty(), "not heard: {missed:#?}");
}

#[test]
fn nothing_else_does() {
    let taken: Vec<&str> = [
        "",
        "yes",
        "stop the music",
        "cancel my subscription",
        "cancel my flight and tell me when it is done",
        "check on the background task",
        "what is the background task doing?",
        "did you stop the download?",
        "how do I stop a download?",
        "should I cancel it?",
        "when will the download stop",
        "the page says to stop the download",
        "tell Bob to cancel the download",
        "type stop the download",
        "don't stop the download",
        "don't cancel it",
        "download it here",
        "find out how to cancel a subscription",
    ]
    .into_iter()
    .filter(|w| stops(w))
    .collect();
    assert!(taken.is_empty(), "taken for a stop: {taken:#?}");
}

#[test]
fn his_newest_words_and_his_yes_count() {
    let now = now();
    let heard = |first: &str, then: &str| {
        Asked::at(0, first, &[then.into()], &[], now).asks_to_stop(TASK, &[])
    };
    assert!(heard("open my email", "and stop the background task"));
    assert!(!heard("stop the download", "no, don't stop it"));
    let after = |reply: &str, said: &str| {
        let before = [Exchange::answered(vec!["hello".into()], reply, now, now)];
        Asked::at(0, said, &[], &before, now).asks_to_stop(TASK, &[])
    };
    assert!(after("Shall I stop the background task?", "yes"));
    assert!(!after("Shall I stop the background task?", "no"));
    assert!(!after("Shall I open the page?", "yes"));
}

/// An earlier turn's stop is spent, and a task cannot stop another.
#[test]
fn only_this_turn_and_only_the_assistant_he_talks_to() {
    let now = now();
    let said = vec!["stop the download".to_string()];
    let before = [Exchange::answered(said, "Okay.", now, now)];
    let asked = Asked::at(0, "what's the weather", &[], &before, now);
    assert!(!asked.asks_to_stop(TASK, &[]));
    for worker in [1, HANDED_BASE] {
        let asked = Asked::new(worker, "stop the background task", &[], &[]);
        assert!(!asked.asks_to_stop(TASK, &[]), "{worker}");
    }
    assert!(!Asked::default().asks_to_stop(TASK, &[]));
}

/// Somebody else is to stop it, or something else is meant by "it".
#[test]
fn a_stop_that_is_not_an_order_about_this_task_does_nothing() {
    let taken: Vec<&str> = [
        "tell Bob to wait and cancel the download",
        "tell Bob, stop the download",
        "open my email, cancel that",
        "my flight is wrong, cancel it",
        "should I open it and cancel the download",
        "stop the download, should I?",
        "stop",
        "cancel the NetBSD download",
    ]
    .into_iter()
    .filter(|w| stops(w))
    .collect();
    assert!(taken.is_empty(), "taken for a stop: {taken:#?}");
}

/// "Which one?" / "the ISO": the request to stop goes on in his answer.
#[test]
fn an_answer_to_which_one_goes_on_with_it() {
    let now = now();
    let said = vec!["cancel the download".to_string()];
    let before = [Exchange::answered(
        said,
        "Which one, the ISO or the manual?",
        now,
        now,
    )];
    let asked = Asked::at(0, "the ISO", &[], &before, now);
    assert!(asked.asks_to_stop(TASK, &[]));
}

const FLIGHT: &str = "find a flight to Denver";

/// With several tasks the one his words fit best, and none when they fit two.
#[test]
fn a_wrong_number_stops_nothing() {
    let asks = |said: &str, task: &str, other: &str| {
        Asked::new(0, said, &[], &[]).asks_to_stop(task, &[other])
    };
    for said in ["stop the download", "cancel the free BSD background task"] {
        assert!(asks(said, TASK, FLIGHT), "{said}");
        assert!(!asks(said, FLIGHT, TASK), "{said}");
    }
    assert!(asks("cancel the flight search", FLIGHT, TASK));
    assert!(!asks("cancel the flight search", TASK, FLIGHT));
    let manual = "download the FreeBSD manual";
    assert!(asks("cancel the ISO download", TASK, manual));
    assert!(!asks("cancel the ISO download", manual, TASK));
    for said in ["stop the background task", "cancel that"] {
        assert!(!asks(said, TASK, FLIGHT), "which one? {said}");
    }
    assert!(!asks("stop the download", TASK, manual), "which one?");
    for said in ["stop all the background tasks", "cancel both downloads"] {
        assert!(
            asks(said, TASK, manual) && asks(said, manual, TASK),
            "{said}"
        );
    }
}

/// No race either: the flight search alone is no download.
#[test]
fn a_general_name_counts_only_for_what_the_task_does() {
    let asks = |said: &str| Asked::new(0, said, &[], &[]).asks_to_stop(FLIGHT, &[]);
    assert!(!asks("stop the download"));
    assert!(asks("stop the search"));
    assert!(asks("stop the background task"));
}

/// "Which one?" / "the ISO" settles it.
#[test]
fn his_answer_says_which_one() {
    let now = now();
    let said = vec!["stop the background task".to_string()];
    let asks = "Which one, the ISO or the flight search?";
    let before = [Exchange::answered(said, asks, now, now)];
    let asked = Asked::at(0, "the ISO", &[], &before, now);
    assert!(asked.asks_to_stop(TASK, &[FLIGHT]));
    assert!(!asked.asks_to_stop(FLIGHT, &[TASK]));
}

#[test]
fn a_name_the_model_spelled_as_one_word_is_known() {
    let task = "Download the latest FreeBSD ISO";
    let asked = Asked::new(0, "cancel the free BSD download", &[], &[]);
    assert!(asked.asks_to_stop(task, &[]));
}
