use super::time::names_a_time;
use super::*;

/// The owner's words, verbatim.
const OWNER: &str = "ChatGPT, open the, find the free BDS Linux distribution ISO and download that \
     in the background for me. Put it in the Downloads folder.";
/// The answer he got, verbatim.
const QUESTION: &str = "Do you mean FreeBSD? It’s a free operating system similar to Linux, but \
     technically separate. I can download its latest stable 64-bit installation ISO to your \
     Downloads folder in the background.";

/// Exchanges a few seconds apart, the last one just before `now`.
fn history(exchanges: &[(&str, &str)], now: Instant) -> Vec<Exchange> {
    let ago = |n: usize| now - Duration::from_secs(5 * n as u64);
    let n = exchanges.len();
    exchanges
        .iter()
        .enumerate()
        .map(|(i, (said, reply))| {
            Exchange::answered(
                vec![said.to_string()],
                reply,
                ago(2 * (n - i)),
                ago(2 * (n - i) - 1),
            )
        })
        .collect()
}

/// A moment with room before it, whenever the computer started.
pub(super) fn now() -> Instant {
    Instant::now() + Duration::from_secs(3600)
}

pub(super) fn asked(request: &str, before: &[(&str, &str)]) -> Asked {
    let now = now();
    Asked::at(0, request, &[], &history(before, now), now)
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
        .chain([("NetBSD", "Which?"); MAX_QUESTIONS])
        .collect();
    assert!(!asked("NetBSD", &old).wants_background(), "too long ago");
}

#[test]
fn only_an_answer_continues_it() {
    let question = [(OWNER, "Do you mean FreeBSD?")];
    for new in [
        "no",
        "no, forget it",
        "never mind",
        "summarize this page",
        "okay, summarize this page",
    ] {
        assert!(!asked(new, &question).wants_background(), "{new}");
    }
    let dropped = [
        (OWNER, "Do you mean FreeBSD?"),
        ("no, forget it", "Okay. Anything else?"),
    ];
    for next in ["summarize this page", "yes"] {
        assert!(!asked(next, &dropped).wants_background(), "{next}");
    }
}

#[test]
fn a_question_waits_a_few_minutes() {
    let now = now();
    let before = history(&[(OWNER, "Do you mean FreeBSD?")], now);
    let wants = |later| Asked::at(0, "yes", &[], &before, now + later).wants_background();
    assert!(wants(Duration::from_secs(120)));
    assert!(!wants(Duration::from_secs(3600)));
}

#[test]
fn a_stopped_turn_ends_the_request() {
    let now = now();
    let stopped = [Exchange::closed(vec![format!("{OWNER} Okay?")], now, now)];
    for next in ["summarize this page", "yes"] {
        assert!(!Asked::at(0, next, &[], &stopped, now).wants_background());
    }
}

#[test]
fn our_offer_counts_only_after_a_plain_yes() {
    let offer = [(
        "download the fedora iso",
        "It is big. Shall I do it in the background?",
    )];
    assert!(asked("yes please", &offer).wants_background());
    for other in [
        "no",
        "no thanks, do it here",
        "summarize this page",
        "the big one",
        "yes, but not in the background",
    ] {
        assert!(!asked(other, &offer).wants_background(), "{other}");
    }
    // The page's words, or an offer that is not what we ask.
    for reply in [
        "The article asks: do apps run in the background? It says yes.",
        "The article asks: do apps run in the background?",
        "I could do it in the background. Is that the right page?",
    ] {
        let read = [("what does the article say", reply)];
        for next in ["summarize this page", "yes"] {
            assert!(!asked(next, &read).wants_background(), "{reply} / {next}");
        }
    }
    let when = [("look up flights", "Shall I do that at 7:15?")];
    assert!(asked("yes", &when).names_a_time());
    assert!(!asked("no", &when).names_a_time());
}

#[test]
fn the_newest_words_win() {
    let now = now();
    let heard = |request: &str, heard: &str| Asked::at(0, request, &[heard.into()], &[], now);
    assert!(heard("download fedora", "do it in the background").wants_background());
    assert!(
        !heard("download it in the background", "no, not in the background").wants_background()
    );
    // Also when it was said before our question.
    let said = vec![OWNER.to_string(), "not in the background".into()];
    let before = [Exchange::answered(said, "Do you mean FreeBSD?", now, now)];
    assert!(!Asked::at(0, "yes", &[], &before, now).wants_background());
    // A time, then "now".
    let later = [(
        "tomorrow download it in the background",
        "Do you mean FreeBSD?",
    )];
    assert!(asked("yes", &later).names_a_time());
    assert!(!asked("yes, do it now", &later).names_a_time());
}

#[test]
fn a_turn_without_words_knows_nothing() {
    let a = Asked::new(0, "", &[], &[]);
    assert!(!a.is_known() && !a.wants_background() && !a.names_a_time());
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
        "Wait two minutes and then check the page",
        "Give it five minutes, then check the page",
        "check the page, an hour should do",
        "every weekday look at the news",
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
        "open a second window",
    ] {
        assert!(!names_a_time(no), "{no}");
    }
}
