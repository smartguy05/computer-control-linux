//! The user's words: direct requests, complaints, the hijack boundary, repeats.

use super::*;

#[test]
fn direct_requests_are_recognised() {
    for text in [
        "report a problem",
        "Report a problem.",
        "please report a problem",
        "I want to report a problem",
        "can you report a problem",
        "report a bug",
        "send a bug report",
        "Could you send a bug report?",
        "tell Anthony it's broken",
        "Tell Anthony something is wrong.",
        "tell anthony it's not working",
        "let Anthony know it's broken",
        "something is wrong, tell my grandson",
        "Something's wrong. Tell my grandson.",
        "tell my helper it's broken",
    ] {
        assert!(is_report_request(text, "Anthony"), "{text:?}");
    }
}

#[test]
fn ordinary_requests_are_not_hijacked() {
    for text in [
        "report on the weather",
        "write a report about the problem with the economy",
        "send a report to my boss",
        "report a problem with my order to Amazon",
        "tell Anthony I'll be late",
        "tell Anthony happy birthday",
        "tell my grandson I love him",
        "email Anthony and tell him it's broken",
        "what's wrong with my printer",
        "find a bug spray",
        "is something wrong with the weather today",
        "",
    ] {
        assert!(!is_report_request(text, "Anthony"), "{text:?}");
    }
}

#[test]
fn without_a_helper_name_only_the_general_words_work() {
    assert!(is_report_request("report a problem", ""));
    assert!(is_report_request("tell my grandson it's broken", ""));
    assert!(!is_report_request("tell Anthony it's broken", ""));
    assert!(
        !is_report_request("tell it's broken", ""),
        "an empty name matches nothing"
    );
    assert!(is_report_request("tell Sam it's broken", "Sam"));
}

#[test]
fn complaints_are_recognised() {
    for text in [
        "that didn't work",
        "That did not work.",
        "it didn't work",
        "that's not right",
        "that's wrong",
        "it's broken",
        "you keep getting it wrong",
        "this isn't working",
        "it's not working",
    ] {
        assert!(is_complaint(text), "{text:?}");
    }
    for text in [
        "open my email",
        "make it work like before",
        "what's the right way to cook rice",
        "is the shop open",
        "",
    ] {
        assert!(!is_complaint(text), "{text:?}");
    }
}

#[test]
fn only_a_whole_complaint_is_nothing_but_a_complaint() {
    for text in [
        "that didn't work",
        "That's not right.",
        "no, that's wrong",
        "you keep getting it wrong",
        "this isn't working",
        "it's still not working",
        "oh no it didn't work again",
    ] {
        assert!(is_whole_complaint(text), "{text:?}");
    }
    for text in [
        "My printer isn't working, can you help me fix it?",
        "It didn't work, try again please",
        "that's not right, the blue one",
        "the sound is not working on my computer",
        "open my email",
        "",
    ] {
        assert!(!is_whole_complaint(text), "{text:?}");
    }
}

#[test]
fn the_same_request_said_again_matches() {
    assert!(same_request("open my email", "Open my email."));
    assert!(same_request("open my email", "open my email please"));
    assert!(same_request("Open my e-mail", "open my email"));
    assert!(same_request("can you open my email", "open my email again"));
    assert!(!same_request("open my email", "open my calendar"));
    assert!(!same_request("open my email", "close my email"));
    assert!(!same_request("", ""));
}

/// What an elderly user says when he wants his helper told, beyond the first
/// list: the reviewer's phrasings and more of the same shapes.
#[test]
fn natural_requests_for_a_report_are_recognised() {
    for text in [
        "report this",
        "report it",
        "Report that, please.",
        "report this problem",
        "send a report",
        "please send a report",
        "tell Anthony it doesn't work",
        "tell Anthony there's something wrong",
        "tell Anthony about this",
        "tell Anthony about it",
        "tell Anthony about the problem",
        "let Anthony know about this",
        "tell my grandson it's not working properly",
        "something's wrong, can you tell my grandson",
        "It's gone wrong again, tell Anthony about this",
        "that didn't work, tell Anthony",
        "it's stuck, let Anthony know",
        "can you tell Anthony it's broken",
        "tell Anthony that it isn't working",
        "it won't work, could you tell my grandson about it",
        "that hasn't worked, report it",
        "nothing happened, so tell my helper",
        "Tell Anthony it went wrong.",
    ] {
        assert!(is_report_request(text, "Anthony"), "{text:?}");
    }
}

/// When unsure, words are an ordinary request.
#[test]
fn the_hijack_boundary_holds() {
    for text in [
        "tell Anthony I'll be late",
        "report on the news",
        "report the news",
        "is something wrong with my email",
        "nothing happened in the news today",
        "tell Anthony",
        "tell Anthony about the party",
        "tell Anthony about my day",
        "tell Anthony the news",
        "report it to the police",
        "send a report to my boss",
        "something's wrong with my printer, tell Anthony",
        "what went wrong in the war",
        "email Anthony and tell him about this",
        "tell Anthony nothing happened at the doctor's",
    ] {
        assert!(!is_report_request(text, "Anthony"), "{text:?}");
    }
}

#[test]
fn natural_complaints_are_recognised() {
    for text in [
        "that hasn't worked",
        "it won't work",
        "nothing happened",
        "it's gone wrong",
        "it went wrong",
        "that's not what I asked for",
        "that's not correct",
        "you did it wrong",
        "it's stuck",
        "it failed",
        "it's gone wrong again",
        "nothing happened again",
        "it's still stuck",
        "that's not correct at all",
        "it isn't working properly",
        "there's something wrong",
    ] {
        assert!(is_complaint(text), "{text:?}");
        assert!(is_whole_complaint(text), "{text:?}");
    }
    for text in [
        "nothing happened in the news today",
        "is something wrong with my email",
        "what went wrong with the economy",
        "the upload failed, try again",
        "my car is stuck in the snow",
        "is that correct",
    ] {
        assert!(!is_complaint(text), "{text:?}");
        assert!(!is_whole_complaint(text), "{text:?}");
    }
}

#[test]
fn long_or_repeated_words_are_quick_and_no_complaint() {
    let long = "it's gone wrong again ".repeat(40);
    let started = std::time::Instant::now();
    assert!(!is_whole_complaint(&long));
    assert!(is_whole_complaint(
        "it's gone wrong again, it's stuck, nothing happened"
    ));
    assert!(started.elapsed() < std::time::Duration::from_millis(500));
}

/// Ordinary answers to the assistant's own questions are never complaints:
/// a film's name, "not right now", a lone word.
#[test]
fn ordinary_answers_are_no_complaint() {
    for text in [
        "Frozen.",
        "frozen",
        "stuck",
        "Failed",
        "crashed",
        "froze",
        "no, not right now",
        "not right now",
        "No, not right now, thanks.",
        "not right away",
        "not responding",
    ] {
        assert!(!is_whole_complaint(text), "{text:?}");
        assert!(!is_complaint(text), "{text:?}");
        assert!(!is_report_request(text, "Anthony"), "{text:?}");
    }
}

/// More of what an elderly user says when something went wrong.
#[test]
fn more_natural_complaints_are_recognised() {
    for text in [
        "it froze",
        "it's frozen",
        "it crashed",
        "it stopped working",
        "it's not responding",
        "nothing came up",
        "it's not doing anything",
        "it doesn't do anything",
        "it won't open",
        "you didn't do what I asked",
        "still nothing",
        "it keeps going wrong",
        "something's gone wrong",
        "something has gone wrong",
        "something went wrong",
        "the computer froze",
        "my computer isn't working",
        "the screen's frozen",
        "it's stuck again",
        "it failed",
    ] {
        assert!(is_complaint(text), "{text:?}");
        assert!(is_whole_complaint(text), "{text:?}");
    }
}

#[test]
fn more_natural_requests_for_a_report_are_recognised() {
    for text in [
        "tell Anthony something's gone wrong",
        "tell Anthony something has gone wrong",
        "tell Anthony it froze",
        "it froze, tell Anthony",
        "it keeps going wrong, tell Anthony",
        "report this to Anthony",
        "report it to my grandson",
        "Report this problem to Anthony, please.",
        "send Anthony a report",
        "send my grandson a report",
        "report this issue",
        "report the issue",
        "tell Anthony the computer isn't working",
        "it crashed, let Anthony know",
        "it's not responding, tell my grandson",
    ] {
        assert!(is_report_request(text, "Anthony"), "{text:?}");
    }
}

/// The boundary, with the new phrasings next to it.
#[test]
fn the_hijack_boundary_holds_for_the_new_phrasings() {
    for text in [
        "tell Anthony I'll be late",
        "report on the news",
        "is something wrong with my email",
        "nothing happened in the news today",
        "Frozen",
        "no, not right now",
        "report it to the police",
        "report this to my bank",
        "send Anthony a birthday card",
        "send Anthony a report about the garden",
        "tell Anthony the computer is new",
        "tell Anthony my computer froze last week at the library",
        "the film Frozen",
        "play Frozen",
        "my email won't open, can you help",
        "something went wrong in the war",
        "tell Anthony something's gone wrong with the car",
    ] {
        assert!(!is_report_request(text, "Anthony"), "{text:?}");
    }
    for text in [
        "play Frozen",
        "the film Frozen",
        "the car is stuck in the snow",
    ] {
        assert!(!is_whole_complaint(text), "{text:?}");
    }
}

/// At the picture question, a no to sending at all ends the whole report; a
/// no to the picture alone does not.
#[test]
fn a_refusal_of_sending_at_all_is_told_from_a_no_to_the_picture() {
    for text in [
        "no, don't send anything",
        "No, don't send anything.",
        "don't send it",
        "no, don't tell him",
        "send nothing",
        "nothing",
        "no, don't report it",
        "I don't want you to send it",
        "please don't send it",
        "no, do not send it",
        "send none of it",
        "tell nobody",
    ] {
        assert!(refuses_sending(text), "{text:?}");
    }
    for text in [
        "no",
        "no thanks",
        "no, just the note",
        "no, don't send a picture",
        "don't include the picture",
        "no, not the screen",
        "text only",
        "yes",
        "yes, send it",
        "",
    ] {
        assert!(!refuses_sending(text), "{text:?}");
    }
}
