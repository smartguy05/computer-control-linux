//! What he says after a request without our having asked anything: words that
//! only say where, how or which go on with it and keep the download it asked
//! for; anything new starts clean (the owner's report, 2026-12-24).

use super::tests::now;
use super::*;

/// As speech to text wrote it.
const HIS: &str = "download the free BSD ISO";
const HERE: &str = "Actually do that here instead of the background.";
/// What the app said to it, which asks nothing.
const LINE: &str = "I'll download the free BSD ISO and tell you when it's ready.";

/// The consent of `said`, a moment after `before` (oldest first).
fn after(before: &[(&str, &str)], said: &str) -> Consent {
    let now = now();
    let history: Vec<Exchange> = before
        .iter()
        .map(|(s, reply)| Exchange::answered(vec![s.to_string()], reply, now, now))
        .collect();
    Asked::at(0, said, &[], &history, now).consent()
}

#[test]
fn his_first_words_ask_for_the_download() {
    let asked = |text: &str| Asked::new(0, text, &[], &[]);
    for text in [
        HIS,
        "Download the free BSD ISO.",
        "Juniper, download the free BSD ISO.",
    ] {
        assert_eq!(asked(text).consent(), Consent::FILE, "{text}");
        assert_eq!(asked(text).place(), Where::Open, "{text}");
    }
    assert_eq!(asked(HIS).task().as_deref(), Some(HIS));
}

#[test]
fn where_how_or_which_keeps_the_download_he_asked_for() {
    for said in [
        HERE,
        "do that here",
        "do it on my screen please",
        "use Chrome",
        "use Firefox instead",
        "in Chrome please",
        "do it with Chrome",
        "the 64-bit one",
        "no, the 64-bit one",
        "yes that one",
        "that one",
        "the latest version please",
    ] {
        assert_eq!(after(&[(HIS, LINE)], said), Consent::FILE, "{said}");
    }
    // A program stays one, and one such word may follow another.
    let app = ("download the VLC installer", "I'll get VLC.");
    assert_eq!(after(&[app], "use Chrome"), Consent::PROGRAM);
    let two = [(HIS, LINE), (HERE, "I opened the FreeBSD page.")];
    assert_eq!(after(&two, "the 64-bit one"), Consent::FILE);
}

#[test]
fn anything_new_starts_clean() {
    for said in [
        "find the NetBSD handbook",
        "look up the weather here",
        "use Chrome to look up flights",
        "open my email in Chrome",
        "show me the news",
        "summarize this page",
        "click that one",
        "do my taxes here",
        "what is that one",
        "is it the 64-bit one?",
        "the page says use Chrome",
        "thanks",
    ] {
        assert_eq!(after(&[(HIS, LINE)], said), Consent::NONE, "{said}");
    }
    // Nor does something new pass it on to what follows.
    let moved_on = [(HIS, LINE), ("open my email", "Your email is open.")];
    assert_eq!(after(&moved_on, "use Chrome"), Consent::NONE);
}

#[test]
fn taking_it_back_ends_it() {
    for said in [
        "never mind",
        "stop",
        "no",
        "do that here, but don't download it",
        "use Chrome, but don't download anything",
    ] {
        assert_eq!(after(&[(HIS, LINE)], said), Consent::NONE, "{said}");
    }
}

/// Only his own request, a moment ago, that was not stopped.
#[test]
fn nothing_else_passes_a_download_on() {
    let looked = ("look up the free BSD ISO", "It is 15.2.");
    assert_eq!(after(&[looked], "use Chrome"), Consent::NONE);
    let offered = ("look up the free BSD ISO", "You can download the ISO.");
    assert_eq!(after(&[offered], "do that here"), Consent::NONE);
    let remote = ("download AnyDesk", "I can't do that.");
    assert_eq!(after(&[remote], "use Chrome"), Consent::NONE);
    let now = now();
    let stopped = [Exchange::closed(vec![HIS.into()], now, now)];
    let asked = Asked::at(0, "do that here", &[], &stopped, now);
    assert_eq!(asked.consent(), Consent::NONE, "he stopped it");
    let old = [Exchange::answered(vec![HIS.into()], LINE, now, now)];
    let later = now + Duration::from_secs(3600);
    let asked = Asked::at(0, "do that here", &[], &old, later);
    assert_eq!(asked.consent(), Consent::NONE, "long ago");
}

/// The task brought here with his sentence keeps its consent for what follows,
/// also after a question he did not answer.
#[test]
fn a_task_brought_here_and_a_question_left_open_go_on_too() {
    let now = now();
    let here = Exchange::answered(vec![HERE.into()], "I opened the page.", now, now);
    let brought = Exchange {
        task: Some(Carried {
            text: HIS.into(),
            consent: Consent::FILE,
        }),
        ..here
    };
    let asked = Asked::at(0, "use Chrome", &[], &[brought], now);
    assert_eq!(asked.consent(), Consent::FILE);
    let asks = "I'll download it. Is the 64-bit release right?";
    assert_eq!(after(&[(HIS, asks)], "do that here"), Consent::FILE);
    let closing = "It is downloading. Is there anything else?";
    assert_eq!(after(&[(HIS, closing)], "use Chrome"), Consent::NONE);
}

/// Where, with what and which in one sentence, or with the file's own word.
#[test]
fn where_with_what_and_which_may_go_together() {
    for said in [
        "Actually do that here in Chrome instead of the background.",
        "do that in Chrome on my screen",
        "The 64-bit ISO",
        "use Chrome for that",
        "Actually do that here instead of the back ground.",
        "Stop, do it here.",
        "Cancel that and do it here instead.",
        "Stop doing that in the background and do it here.",
        "use Firefox and get the 64-bit one",
    ] {
        assert_eq!(after(&[(HIS, LINE)], said), Consent::FILE, "{said}");
    }
    for said in [
        "never mind the 64-bit one",
        "forget that one",
        "the 64-bit manual",
        "Chrome",
        "stop using Chrome",
        "put that on my calendar",
        "do it in Chrome tomorrow",
    ] {
        assert_eq!(after(&[(HIS, LINE)], said), Consent::NONE, "{said}");
    }
}
