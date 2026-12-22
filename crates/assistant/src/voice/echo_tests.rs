use super::*;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn one_clear_line_either_way() {
    let on = startup_line(true, "");
    assert!(on.contains("echo cancellation"), "{on}");
    assert!(on.contains("default speaker"), "{on}");
    let off = startup_line(false, "USB Headset");
    assert!(off.contains("no echo cancellation"), "{off}");
    assert!(off.contains("USB Headset"), "{off}");
    assert!(!off.contains('\n') && !on.contains('\n'));
}

#[test]
fn a_line_names_the_wake_word_only_when_it_says_it() {
    // The greeting, the idle reminder, help and replies that name it, and
    // spellings one letter off.
    for line in [
        "Hello! I'm ready. Just say Juniper when you need me.",
        "I'm still here. Say Juniper if you need anything.",
        "To stop me, say Juniper, stop.",
        "Juniper's here.",
        "Say 'juniper' and then what you want.",
        "The JUNIPER berries are ripe.",
        "Say June per.",
    ] {
        assert!(names_wake(line, "juniper"), "{line}");
    }
    // Not the lenient wake word check: ordinary words that start like the
    // name never guard a line, so his wake word still cuts it off.
    for line in [
        "It is 3 PM.",
        "The paper is on your desk.",
        "I opened your email from June.",
        "Your junior account is open.",
        "You have an email from Janice.",
        "The fox jumped over it.",
        "Jupiter, Jasper, Javier and Juliet are in the jungle.",
        "Searching the web.",
        "Still working on it.",
        "Should I send it? Say yes or no.",
        "",
    ] {
        assert!(!names_wake(line, "juniper"), "{line}");
    }
    assert!(names_wake("Say hey computer to wake me.", "hey computer"));
    for line in [
        "I've completed that for you.",
        "Let me compare the two prices.",
        "The counter, the chapter, the consumer: it is complex.",
    ] {
        assert!(!names_wake(line, "hey computer"), "{line}");
    }
    assert!(!names_wake("Say hello.", ""), "no phrase: nothing to guard");
}

fn own() -> OwnVoice {
    OwnVoice::new(Some("juniper"))
}

#[test]
fn a_line_naming_the_wake_word_is_guarded_while_it_plays_and_for_the_tail() {
    let t = Instant::now();
    let mut o = own();
    o.began();
    o.text("Hello! Just say Juniper when you need me.");
    assert!(o.guarded(t), "while it plays");
    o.ended(t + ms(100));
    assert!(o.guarded(t + ms(100) + ECHO_TAIL - ms(1)), "the echo tail");
    assert!(!o.guarded(t + ms(100) + ECHO_TAIL), "after the tail");
    assert_eq!(
        o.guarded_line(),
        Some("Hello! Just say Juniper when you need me.")
    );
}

#[test]
fn a_line_without_the_wake_word_keeps_the_barge_in() {
    let t = Instant::now();
    let mut o = own();
    o.began();
    o.text("It is 3 PM.");
    assert!(!o.guarded(t));
    assert!(o.hears_itself(t, None), "but it is our own voice");
    o.ended(t);
    assert!(!o.guarded(t));
    assert_eq!(o.guarded_line(), None);
}

#[test]
fn a_streamed_reply_is_guarded_from_the_sentence_that_names_it() {
    let t = Instant::now();
    let mut o = own();
    o.began();
    o.text("It is sunny. ");
    assert!(!o.guarded(t), "the first sentence does not name it");
    // The name split across two pieces of the stream.
    o.text("If you need more, say Juni");
    o.text("per again.");
    assert!(o.guarded(t), "from the sentence that names it");
    o.ended(t + ms(2000));
    assert!(o.guarded(t + ms(2000)));
}

#[test]
fn our_own_sound_is_heard_until_its_real_end_and_the_tail() {
    let t = Instant::now();
    let mut o = own();
    assert!(!o.hears_itself(t, None));
    // A cue that leaves the speaker at t + 150 ms.
    o.cue(t + ms(150));
    assert!(o.hears_itself(t + ms(150) + ECHO_TAIL - ms(1), None));
    assert!(!o.hears_itself(t + ms(150) + ECHO_TAIL, None));
    assert!(!o.guarded(t), "a cue never names the wake word");
    // The speaker says its sound lasts longer (a Bluetooth link): that counts.
    let later = t + ms(600);
    assert!(o.hears_itself(later + ECHO_TAIL - ms(1), Some(later)));
    // A line ending earlier does not pull the end back.
    o.began();
    o.ended(t);
    assert!(o.hears_itself(t + ms(150) + ECHO_TAIL - ms(1), None));
}

#[test]
fn a_line_dropped_unfinished_still_ends_its_guard() {
    let t = Instant::now();
    let mut o = own();
    o.began();
    o.text("Say Juniper.");
    o.ended(t);
    assert!(!o.guarded(t + ECHO_TAIL));
    assert!(!o.hears_itself(t + ECHO_TAIL, None));
}

#[test]
fn a_stop_said_over_a_guarded_line_is_his_when_the_line_has_no_stop_word() {
    let greeting = "Hello! Just say Juniper when you need me.";
    for heard in [
        "Juniper, stop.",
        "Juniper stop when you need me",
        "say Juniper cancel",
        "Juniper, never mind.",
        "June per, stop!",
    ] {
        assert!(spoken_stop(heard, greeting, "juniper"), "{heard}");
    }
    for heard in [
        // Our own words, echoed.
        "Just say Juniper when you need me.",
        "Juniper when you need me",
        // Him, but not a stop: wait for the line to end.
        "Juniper, what time is it?",
        "Juniper, no.",
        "",
    ] {
        assert!(!spoken_stop(heard, greeting, "juniper"), "{heard}");
    }
    // The line itself says a stop word: an echo cannot be told from him.
    for line in [
        "To stop me, say Juniper, stop.",
        "Say Juniper, cancel, to cancel.",
        "If you change your mind, say Juniper, never mind.",
    ] {
        assert!(!spoken_stop("Juniper, stop.", line, "juniper"), "{line}");
    }
}

#[test]
fn a_stop_after_the_name_is_his_even_when_the_line_says_a_stop_word() {
    // A guarded line that itself says "cancel" or "stop" somewhere: his
    // "Juniper, stop" over it still stops it.
    let line = "Juniper here. You have an email from Bob: please cancel my order.";
    for heard in [
        "juniper here you have an email from bob please cancel juniper stop",
        "please cancel my order. Juniper, stop.",
        "cancel my order Juniper never mind",
        "my order. Juniper, please stop!",
    ] {
        assert!(spoken_stop(heard, line, "juniper"), "{heard}");
    }
    for heard in [
        // Our own words, echoed: the stop word is not after the name.
        "Juniper here. You have an email from Bob: please cancel my order.",
        "please cancel my order",
        "Juniper here you have",
    ] {
        assert!(!spoken_stop(heard, line, "juniper"), "{heard}");
    }
    // A plain stop (no name) still counts over a line with no stop word.
    let greeting = "Hello! Just say Juniper when you need me.";
    assert!(spoken_stop("when you need me. Stop!", greeting, "juniper"));
    assert!(!spoken_stop(
        "please cancel my order. Stop!",
        line,
        "juniper"
    ));
}

#[test]
fn a_past_moment_is_judged_by_what_played_then() {
    let t = Instant::now();
    let mut o = own();
    o.began_at(t + ms(1000));
    assert!(!o.heard_at(t + ms(500), None), "before the line began");
    assert!(o.heard_at(t + ms(1000), None), "while it plays");
    o.ended(t + ms(2000));
    assert!(o.heard_at(t + ms(1500), None));
    assert!(
        o.heard_at(t + ms(2000) + ECHO_TAIL - ms(1), None),
        "its echo"
    );
    assert!(!o.heard_at(t + ms(2000) + ECHO_TAIL, None));
    assert!(!o.heard_at(t + ms(500), None), "still not before it");
    // The speaker says the last sound lasted longer.
    assert!(o.heard_at(t + ms(2500), Some(t + ms(2400))));
    // A cue whose start is not known covers what came before it.
    o.cue(t + ms(100));
    assert!(o.heard_at(t, None));
    o.cue_from(t + ms(3000), t + ms(3100));
    assert!(!o.heard_at(t + ms(2900), None) && o.heard_at(t + ms(3050), None));
}
