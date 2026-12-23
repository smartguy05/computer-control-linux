use super::*;

/// The owner's words, verbatim.
const OWNER: &str = "ChatGPT, open the, find the free BDS Linux distribution ISO and download that \
     in the background for me. Put it in the Downloads folder.";
/// The answer he got, verbatim.
const QUESTION: &str = "Do you mean FreeBSD? It’s a free operating system similar to Linux, but \
     technically separate. I can download its latest stable 64-bit installation ISO to your \
     Downloads folder in the background.";

fn history(exchanges: &[(&str, &str)]) -> Vec<ChatTurn> {
    let turn = |role, text: &str| ChatTurn {
        role,
        text: text.into(),
    };
    exchanges
        .iter()
        .flat_map(|(u, a)| [turn(Role::User, u), turn(Role::Assistant, a)])
        .collect()
}

fn asked(request: &str, before: &[(&str, &str)]) -> Asked {
    Asked::new(0, request, &[], &history(before))
}

#[test]
fn a_request_goes_on_after_its_question() {
    for answer in [
        "yes",
        "FreeBSD, yes",
        "no, I meant NetBSD",
        "the second one",
    ] {
        let a = asked(answer, &[(OWNER, QUESTION)]);
        assert!(a.wants_background(), "{answer}");
        assert!(!a.names_a_time(), "{answer}");
    }
    // Two questions in a row.
    let two = [(OWNER, "Do you mean FreeBSD?"), ("yes", "The 64-bit one?")];
    assert!(asked("yes", &two).wants_background());
}

#[test]
fn an_answered_request_is_over() {
    let done = [(OWNER, "It is downloaded.")];
    assert!(!asked("what's the weather", &done).wants_background());
    let between = [(OWNER, "Do you mean FreeBSD?"), ("yes", "Started.")];
    assert!(!asked("thanks", &between).wants_background());
    let old: Vec<(&str, &str)> = [(OWNER, "Which?")]
        .into_iter()
        .chain([("a", "Which?"); MAX_QUESTIONS])
        .collect();
    assert!(!asked("b", &old).wants_background(), "too long ago");
}

#[test]
fn our_offer_counts_only_when_he_does_not_turn_it_down() {
    let offer = [(
        "download the fedora iso",
        "It is big. Shall I do it in the background?",
    )];
    assert!(asked("yes please", &offer).wants_background());
    assert!(!asked("no", &offer).wants_background());
    assert!(!asked("no thanks, do it here", &offer).wants_background());
    let when = [("look up flights", "Shall I do that at 7:15?")];
    assert!(asked("yes", &when).names_a_time());
    assert!(!asked("no", &when).names_a_time());
}

#[test]
fn what_he_says_while_it_runs_counts() {
    let a = Asked::new(
        0,
        "download fedora",
        &["do it in the background".into()],
        &[],
    );
    assert!(a.wants_background());
}

#[test]
fn a_turn_without_words_knows_nothing() {
    let a = Asked::new(0, "", &[], &[]);
    assert!(!a.is_known() && !a.wants_background() && !a.names_a_time());
}

#[test]
fn background_is_heard_anywhere_but_not_in_a_question_about_the_screen() {
    for yes in [
        OWNER,
        "can you download the Fedora ISO in the background and tell me when it's there",
        "Run a background task that compares flights, please",
        "book a table, meanwhile play music",
        "find flights to Denver behind the scenes please",
    ] {
        assert!(mentions_background(yes), "{yes}");
    }
    for no in [
        "what is in the background of this picture?",
        "who's in the background",
        "change my desktop background to blue",
        "download the Fedora ISO",
    ] {
        assert!(!mentions_background(no), "{no}");
    }
}

#[test]
fn a_time_is_heard_in_its_many_forms() {
    for yes in [
        "in two minutes",
        "in a minute, look up flights",
        "in a couple of minutes check the oven page",
        "do it a minute from now",
        "at 7:06 PM",
        "at 7",
        "at seven, find the news",
        "7pm please",
        "around 7 pm",
        "half past six",
        "tonight",
        "tomorrow morning",
        "this evening",
        "on Friday",
        "every day at 8",
        "every hour",
        "later",
        "in a little while look it up",
        "schedule a download of the ISO",
        "remind me to call Sam",
        "in half an hour",
        "in a bit",
        "a few minutes later",
    ] {
        assert!(names_a_time(yes), "{yes}");
    }
    for no in [
        OWNER,
        QUESTION,
        "yes",
        "find today's top Linux story in the background",
        "find this morning's news",
        "do it now",
        "as soon as you can, find the news",
        "download the 64-bit ISO of Fedora 41",
        "find the second result",
        "I am looking for a flight for two",
        "download version 14.3",
        "find a program with a spam filter",
    ] {
        assert!(!names_a_time(no), "{no}");
    }
}
