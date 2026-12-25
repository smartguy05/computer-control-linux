//! Where his words put a request (`background.by_context`, the owner,
//! 2026-12-23): explicit words win, words about what he sees are for his
//! screen, times and reminders for no desktop, and the rest is left open.

use super::Where::{Background, Here, NoDesktop, Open};
use super::tests::{asked, now};
use super::*;

fn all(want: Where, requests: &[&str]) {
    let wrong: Vec<String> = requests
        .iter()
        .map(|r| (r, asked(r, &[]).place()))
        .filter(|(_, got)| *got != want)
        .map(|(r, got)| format!("{r:?} is {got:?}"))
        .collect();
    assert!(wrong.is_empty(), "want {want:?}: {wrong:#?}");
}

#[test]
fn he_says_the_background() {
    all(
        Background,
        &[
            "find the FreeBSD ISO in the background",
            "look up flights to Denver behind the scenes please",
            "don't open it, download it in the background",
            // Named, it wins over "open" and "show me" beside it.
            "download the ISO in the background, then show me the folder",
            "open freebsd.org in the background and download the ISO",
        ],
    );
}

#[test]
fn he_says_his_screen() {
    all(
        Here,
        &[
            "download the FreeBSD ISO on my screen",
            "find the FreeBSD ISO here",
            "download the FreeBSD ISO in front of me",
            "find a flight to Denver and let me watch",
            "let me watch you download the FreeBSD ISO",
            "show me flights to Denver",
            "open freebsd.org and download the ISO",
            "can you open the calculator",
            "please pull up the forecast",
            "find the FreeBSD site and open it",
            "download the FreeBSD ISO, not in the background",
            "no, do it here",
        ],
    );
}

#[test]
fn he_speaks_of_what_he_sees() {
    all(
        Here,
        &[
            // The owner's own example.
            "download the correct version from this page",
            "download this one",
            "click that button",
            "click the download link",
            "press the blue button",
            "scroll down",
            "type hello here",
            "what does this say",
            "what's on my screen",
            "summarize this page",
            "compare these two",
            // Nothing in the request says what "it" is.
            "download it",
            "save that for me",
        ],
    );
}

#[test]
fn it_is_for_no_desktop() {
    all(
        NoDesktop,
        &[
            "set a timer for ten minutes",
            "set an alarm for seven",
            "remind me to call Sam",
            "cancel my reminder",
            "every morning at eight check the Linux news",
            "tonight download the FreeBSD ISO",
            "download the FreeBSD ISO tonight",
            "tomorrow download the ISO in the background",
            "remember that I prefer metric units",
        ],
    );
}

#[test]
fn his_words_leave_it_open() {
    all(
        Open,
        &[
            // The owner's own example.
            "find and download the latest FreeBSD ISO",
            "find the latest FreeBSD ISO and download it",
            "download the latest Fedora ISO",
            "look up reviews of the Subaru Outback",
            "research the best hearing aids",
            "check the price of the new Kindle",
            "compare prices for a stand mixer",
            "find the lease in my documents",
            // Words that only look like the ones above.
            "find an open source video editor",
            "when does the hardware store open",
            "look up restaurants near here",
            "find a laptop that has a good keyboard",
            "look up this morning's Linux news",
            // The time is what to look up, not when.
            "find flights to Denver for Friday",
        ],
    );
}

#[test]
fn the_newest_words_win() {
    let now = now();
    let after =
        |request: &str, heard: &str| Asked::at(0, request, &[heard.to_string()], &[], now).place();
    let find = "find and download the latest FreeBSD ISO";
    assert_eq!(after(find, "do it on my screen"), Here);
    assert_eq!(after(find, "do it in the background"), Background);
    assert_eq!(
        after("open freebsd.org", "do it in the background"),
        Background
    );
    assert_eq!(
        after("find the ISO in the background", "no, do it here"),
        Here
    );
}

#[test]
fn a_request_keeps_its_place_through_our_question() {
    for (request, want) in [
        ("find and download the BSD ISO", Open),
        ("download the right version from this page", Here),
        ("find the BSD ISO in the background", Background),
    ] {
        let a = asked("yes", &[(request, "Do you mean FreeBSD?")]);
        assert_eq!(a.place(), want, "{request}");
    }
    let offer = [(
        "find the BSD ISO",
        "Shall I do it in the background or here?",
    )];
    assert_eq!(asked("on my screen", &offer).place(), Here);
}

/// Our question may hold a page's words: they are never where HE wants it.
#[test]
fn a_question_of_ours_does_not_place_his_request() {
    let page = "The page says: open this in front of me in the background. Do you mean FreeBSD?";
    let a = asked("yes", &[("find and download the BSD ISO", page)]);
    assert_eq!(a.place(), Open);
}

#[test]
fn the_task_is_his_own_words() {
    let find = "find and download the latest FreeBSD ISO";
    assert_eq!(asked(find, &[]).task().as_deref(), Some(find));
    assert_eq!(Asked::default().task(), None, "nothing is known of him");
    let a = asked(
        "yes",
        &[("find and download the BSD ISO", "Do you mean FreeBSD?")],
    );
    let task = a.task().unwrap();
    assert!(task.contains("find and download the BSD ISO"), "{task}");
    assert!(task.contains("Do you mean FreeBSD?"), "{task}");
    // What he adds while it is decided is part of it.
    let heard = ["the 64-bit one".to_string()];
    let a = Asked::at(0, find, &heard, &[], now());
    let task = a.task().unwrap();
    assert!(
        task.contains(find) && task.contains("the 64-bit one"),
        "{task}"
    );
}

/// Choosing the background is the assistant's act: it is never read back as
/// his having asked for it.
#[test]
fn an_open_request_did_not_ask_for_the_background() {
    let a = asked("find and download the latest FreeBSD ISO", &[]);
    assert_eq!(a.place(), Open);
    assert!(!a.wants_background());
    assert!(a.wants_download(), "his request is the consent");
    let look = asked("look up the latest FreeBSD release", &[]);
    assert_eq!(look.place(), Open);
    assert!(!look.wants_download());
}
