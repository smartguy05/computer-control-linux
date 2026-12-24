//! Words a review found in the wrong place (2026-12-23): descriptions read as
//! orders, dates read as pointing or as a time to do it at, and an answer that
//! goes on with the request it answers.

use super::Where::{Here, NoDesktop, Open};
use super::tests::asked;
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
fn what_describes_the_thing_is_no_order() {
    all(
        Open,
        &[
            "find hotels in Denver that are cheap and close to the airport",
            "find a hotel in Denver, close to the airport",
            "find a pharmacy that is nearby and open 24 hours",
            "find a pharmacy that is nearby and open all night",
            "find a cafe that is quiet and open past ten",
            "find a store that is near me and open this weekend",
            "find a store that is near me and open right now",
            "find a bakery, open early, near the station",
            "compare the battery and display of the two Kindles",
            "compare the size and type of the two drives",
            "find a video editor that is free and open source",
        ],
    );
    all(
        Here,
        &[
            "find the FreeBSD site and open it",
            "find the FreeBSD site, then open the download page",
            "find the lease and open the folder",
            "look up the weather and close the window",
            "find the FreeBSD site and scroll down",
            "find the ISO and click the link",
            "find the ISO and show me the folder",
            "find the ISO. Open Files.",
            "open all my photos",
            "close the window",
        ],
    );
}

#[test]
fn a_this_may_be_a_date_or_a_manner_of_speaking() {
    all(
        Open,
        &[
            "find concerts in Denver this July",
            "find concerts in Denver this march",
            "find the cheapest flight to Portland this coming Friday",
            "look up what happened in Denver this past week",
            "find a camp for this holiday",
            "find me one of those robot vacuums",
            "what concerts are in Denver this October",
            "find that hardware store in Denver",
        ],
    );
    all(
        Here,
        &[
            "download this",
            "download this for me",
            "download one of these",
            "compare these two",
            "find this on another site",
            "look up what this means",
            "download this version",
            "find out who sang this song",
            "translate this paragraph",
            "download the ISO from this page",
            "find the price of that one",
        ],
    );
}

#[test]
fn a_time_may_describe_what_to_fetch_or_ask_about() {
    all(
        Open,
        &[
            "download a ten minute meditation",
            "get the Monday crossword",
            "download the crossword from Monday",
            "get the weekly ad for the hardware store",
            "how much are flights to Denver tomorrow",
            "when does the hardware store open on Sunday",
            "is there a concert in Denver this weekend",
            "can you tell me what the weather is tomorrow",
        ],
    );
    all(
        NoDesktop,
        &[
            "download the ISO in ten minutes",
            "download the ISO at 7",
            "get the crossword by 7:30",
            "download the ISO tomorrow",
            "download the ISO on Monday please",
            "download the ISO tomorrow morning",
            "download the ISO in the evening",
            "download the ISO tonight and tell me when it's there",
            "download the ISO next week",
            "wait two minutes and then download the ISO",
            "download the news every morning",
            "download it later",
            "how long is left on my timer",
            "what alarms do I have",
        ],
    );
}

/// "Yes, and download it" is still about what we asked: a task of its own
/// would say nothing of what to download.
#[test]
fn an_answer_that_goes_on_keeps_its_request() {
    let mean = [("find the BSD ISO", "Do you mean FreeBSD?")];
    for reply in [
        "yes, and download it",
        "Yes, get the newest one",
        "yes, and save it in Downloads",
        "yes, please download",
        "yes, download the latest version",
    ] {
        let a = asked(reply, &mean);
        assert_eq!(a.place(), Open, "{reply}");
        let task = a.task().unwrap();
        for part in ["find the BSD ISO", "Do you mean FreeBSD?", reply] {
            assert!(task.contains(part), "{reply}: {task}");
        }
    }
    let page = [("download the right one from this page", "The amd64 one?")];
    assert_eq!(asked("yes, and download it", &page).place(), Here);
    // A request with an object of its own is a new one.
    let task = asked("yes, look up flights to Denver", &mean).task();
    assert_eq!(task.as_deref(), Some("yes, look up flights to Denver"));
    // After a finished task nothing says what "it" is: never on its own.
    let done = [("find the BSD ISO", "I found it. Anything else?")];
    assert_eq!(asked("yes, and download it", &done).place(), Here);
}

/// His wish for the background holds through "show me when it's done", and
/// ends with a plain "on my screen".
#[test]
fn a_wish_for_the_background_holds_until_he_takes_it_back() {
    let find = "find the BSD ISO in the background and tell me when it's there";
    let before = [(find, "Do you mean FreeBSD?")];
    for chooses in [true, false] {
        for reply in [
            "yes",
            "Yes, and show me when it's done",
            "yes, then open it",
            "yes, this one",
        ] {
            let a = asked(reply, &before);
            assert!(a.keeps_background(chooses), "{reply} {chooses}");
        }
        assert!(!asked("yes, but do it here", &before).keeps_background(chooses));
        assert!(!asked("find the ISO", &[]).keeps_background(chooses));
    }
    assert!(!asked("yes, on my screen", &before).keeps_background(true));
    assert!(asked("yes, on my screen", &before).keeps_background(false));
}
