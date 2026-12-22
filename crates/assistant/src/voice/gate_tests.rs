use super::*;

#[test]
fn verifies_the_wake_phrase_and_rejects_look_alikes() {
    for heard in [
        "Juniper.",
        "Tuniper",
        "juniper open my email",
        "Hey, Juniper!",
        "Jennifer go ahead and",
        "June per",
        "Junipur",
    ] {
        assert!(heard_phrase(heard, "juniper"), "{heard}");
    }
    for heard in [
        "Paper",
        "Tune.",
        "June",
        "Jenny",
        "Juno",
        "dinner",
        "",
        "[BLANK_AUDIO]",
        "the paper",
    ] {
        assert!(!heard_phrase(heard, "juniper"), "{heard}");
    }
    assert!(heard_phrase("hey computer", "hey computer"));
}

#[test]
fn confident_detections_skip_the_whisper_check() {
    assert!(confident(0.7, 0.45));
    assert!(!confident(0.5, 0.45));
    assert!(!confident(0.62, 0.5));
    assert!(confident(0.71, 0.5));
}

#[test]
fn strips_wake_phrase_and_clipped_tails() {
    assert_eq!(
        strip_wake("Juniper, open my email.", "juniper"),
        "open my email."
    );
    assert_eq!(strip_wake("per open my email", "juniper"), "open my email");
    assert_eq!(
        strip_wake("tuniper, open my email.", "juniper"),
        "open my email."
    );
    assert_eq!(strip_wake("Junipers open files", "juniper"), "open files");
    assert_eq!(strip_wake("niper... open files", "juniper"), "open files");
    assert_eq!(strip_wake("Juniper.", "juniper"), "");
    assert_eq!(
        strip_wake("Hey computer, what time is it?", "hey computer"),
        "what time is it?"
    );
    assert_eq!(strip_wake("open my email", "juniper"), "open my email");
    // A real word that merely ends the same way is kept if it is one letter.
    assert_eq!(strip_wake("r is a letter", "juniper"), "r is a letter");
    // Unrelated first words are never removed.
    assert_eq!(
        strip_wake("paper towels please", "juniper"),
        "paper towels please"
    );
}

#[test]
fn a_barge_in_drops_our_own_words_before_the_wake_word() {
    // He said the name over our reply: the clip starts with our words.
    for (heard, command) in [
        (
            "sunny all day. Juniper, what time is it?",
            "what time is it?",
        ),
        ("the weather is Jennifer open my email", "open my email"),
        ("is June per stop", "stop"),
        ("Juniper, stop.", "stop."),
        // Only the first: a name in the command itself stays.
        (
            "it is. Juniper, open the Juniper folder",
            "open the Juniper folder",
        ),
        // Only a clipped tail of the name: as `strip_wake`.
        ("per open my email", "open my email"),
    ] {
        assert_eq!(after_wake(heard, "juniper"), command, "{heard}");
    }
    // No sign of the name at all: the clip may be only our own line (a
    // confident fire on one of our words), so nothing is his command.
    for heard in ["open my email", "about the rent, see you tomorrow", ""] {
        assert_eq!(after_wake(heard, "juniper"), "", "{heard}");
    }
    assert_eq!(
        after_wake("so it said hey computer what time", "hey computer"),
        "what time"
    );
}

#[test]
fn follow_ups_that_start_with_the_name_are_addressed() {
    assert_eq!(
        addressed_by_name("Juniper, and the cheaper one?", "juniper").as_deref(),
        Some("and the cheaper one?")
    );
    assert_eq!(
        addressed_by_name("hmm, I'll have to think about this", "juniper"),
        None
    );
    assert_eq!(addressed_by_name("paper towels", "juniper"), None);
}

#[test]
fn the_wake_word_in_our_own_line_is_never_a_barge_in() {
    // A line naming it plays (or just ended): our own word, checked
    // only for a stop said over it.
    for window in [Window::Closed, Window::FollowUp, Window::CarryOn] {
        assert_eq!(decide(true, true, true, true, window), Decision::OwnWake);
        assert_eq!(decide(true, false, false, true, window), Decision::OwnWake);
    }
    // Without a detection the guard changes nothing.
    assert_eq!(
        decide(false, true, false, true, Window::FollowUp),
        Decision::FollowUp
    );
}

#[test]
fn wake_word_always_wins() {
    assert_eq!(
        decide(true, false, true, false, Window::Closed),
        Decision::Wake
    );
    assert_eq!(
        decide(true, true, false, false, Window::FollowUp),
        Decision::Wake
    );
}

#[test]
fn follow_up_only_in_window_and_not_while_speaking() {
    assert_eq!(
        decide(false, true, false, false, Window::FollowUp),
        Decision::FollowUp
    );
    assert_eq!(
        decide(false, true, false, false, Window::Closed),
        Decision::Nothing
    );
    assert_eq!(
        decide(false, true, true, false, Window::FollowUp),
        Decision::Nothing
    );
}

#[test]
fn silence_does_nothing() {
    assert_eq!(
        decide(false, false, false, false, Window::FollowUp),
        Decision::Nothing
    );
    assert_eq!(
        decide(false, false, false, false, Window::Closed),
        Decision::Nothing
    );
}

#[test]
fn speech_just_after_a_command_carries_on() {
    assert_eq!(
        decide(false, true, false, false, Window::CarryOn),
        Decision::CarryOn
    );
}

#[test]
fn the_carry_on_never_hears_our_own_voice_or_silence() {
    // Our reply, the heard or working tone: never him going on.
    assert_eq!(
        decide(false, true, true, false, Window::CarryOn),
        Decision::Nothing
    );
    assert_eq!(
        decide(false, false, false, false, Window::CarryOn),
        Decision::Nothing
    );
}

#[test]
fn the_wake_word_in_the_carry_on_window_is_a_new_command() {
    assert_eq!(
        decide(true, true, false, false, Window::CarryOn),
        Decision::Wake
    );
}

#[test]
fn whisper_noise_markers() {
    for t in [
        "",
        "  ",
        "[BLANK_AUDIO]",
        "(music)",
        "*coughs*",
        "...",
        "[ Silence ]",
    ] {
        assert!(is_noise(t), "{t:?}");
    }
    assert!(!is_noise("open firefox"));
    assert!(!is_noise("What's the time?"));
}
