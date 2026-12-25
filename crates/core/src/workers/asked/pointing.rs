//! Whether words are about his screen: they name it ("on my screen", "open
//! …", "show me …"), or speak of what is on it ("this page", "click …").

use super::answer::{PICKS, REQUESTS, YES};
use super::orders::{orders, seeks};
use super::{find, has, place, words};

/// Ways to name his screen, or to ask to see it done.
const SCREEN: [&str; 8] = [
    "on my screen",
    "on the screen",
    "in front of me",
    "let me watch",
    "let me see",
    "want to watch",
    "so i can watch",
    "so i can see",
];
/// Putting something in front of him.
const SHOWS: [&str; 10] = [
    "open",
    "pull up",
    "bring up",
    "show me",
    "show us",
    "go to",
    "navigate to",
    "launch",
    "display",
    "switch to",
];
/// Acting on what is there.
const ACTS: [&str; 14] = [
    "click",
    "double click",
    "right click",
    "press",
    "tap",
    "scroll",
    "type",
    "drag",
    "hover",
    "paste",
    "close",
    "minimize",
    "maximize",
    "undo",
];
/// "Near here" is where he lives, not his screen.
const AROUND_HERE: [&str; 9] = [
    "near", "around", "from", "by", "to", "close", "outside", "nearby", "between",
];
/// Said after "here" without changing it.
const AFTER_HERE: [&str; 5] = ["please", "now", "instead", "thanks", "too"];
/// What a "this" or "that" on his screen is.
const THINGS: [&str; 26] = [
    "page", "site", "website", "window", "tab", "button", "link", "file", "document", "article",
    "picture", "image", "photo", "video", "app", "program", "email", "message", "result", "screen",
    "text", "table", "form", "map", "folder", "error",
];
/// The same in a request itself. In an answer to a question of ours it may be
/// one we asked about.
const NAMED_THINGS: [&str; 30] = [
    "version",
    "release",
    "song",
    "track",
    "movie",
    "episode",
    "item",
    "product",
    "book",
    "game",
    "paper",
    "pdf",
    "recipe",
    "post",
    "comment",
    "list",
    "chart",
    "word",
    "name",
    "number",
    "address",
    "code",
    "icon",
    "menu",
    "box",
    "field",
    "paragraph",
    "sentence",
    "installer",
    "listing",
];
/// "These two", "this one".
const COUNTS: [&str; 7] = ["one", "ones", "two", "three", "four", "five", "both"];
/// After a "this" that stands alone ("find this on another site", "look up
/// what this means").
const AFTER_THIS: [&str; 26] = [
    "is", "are", "was", "were", "means", "mean", "says", "say", "does", "costs", "cost", "works",
    "for", "and", "or", "on", "in", "with", "to", "from", "at", "please", "now", "about", "again",
    "here",
];
/// "This morning's news" is about a time.
pub(super) const TIMES: [&str; 47] = [
    "morning",
    "afternoon",
    "evening",
    "night",
    "day",
    "days",
    "week",
    "weekend",
    "month",
    "year",
    "hour",
    "season",
    "time",
    "spring",
    "summer",
    "fall",
    "autumn",
    "winter",
    "christmas",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "quarter",
    "century",
    "decade",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "coming",
    "past",
    "term",
    "semester",
    "holiday",
    "holidays",
];
/// Before a "that" that points ("save that", "from that page"); after a noun
/// it only joins ("a laptop that has …").
const BEFORE_THAT: [&str; 14] = [
    "from", "on", "in", "of", "with", "about", "to", "for", "is", "does", "and", "then", "me", "at",
];
/// After a "that" that joins ("check that it works").
const JOINED: [&str; 18] = [
    "it", "the", "they", "he", "she", "i", "you", "we", "there", "a", "an", "my", "is", "are",
    "was", "has", "have", "can",
];
/// Around an "it" that nothing in the request explains.
const AROUND_IT: [&str; 17] = [
    "and", "then", "to", "me", "up", "down", "you", "please", "just", "i", "want", "need", "like",
    "would", "will", "okay", "now",
];

fn is(word: &str, of: &[&str]) -> bool {
    of.contains(&word)
}

fn at(w: &[String], i: usize) -> &str {
    w.get(i).map_or("", String::as_str)
}

/// Whether `clause` ends in "here", on his screen.
fn ends_here(clause: &[String]) -> bool {
    let Some(i) = clause.iter().rposition(|w| !is(w, &AFTER_HERE)) else {
        return false;
    };
    clause[i] == "here" && !(i > 0 && is(&clause[i - 1], &AROUND_HERE))
}

/// Whether `clause` holds one of `phrases`, and no "not" before it.
fn names(clause: &[String], phrases: &[&str]) -> bool {
    phrases
        .iter()
        .filter_map(|p| find(clause, p))
        .any(|i| !clause[..i].iter().any(|w| place::denies(w)))
}

/// Whether `text` says to do it where he sees it.
pub(super) fn names_his_screen(text: &str) -> bool {
    place::clauses(text)
        .iter()
        .any(|c| names(c, &SCREEN) || ends_here(c))
        || orders(text)
            .iter()
            .any(|t| SHOWS.iter().any(|p| find(t, p) == Some(0)))
}

/// Whether `text` plainly takes a wish for the background back: "on my
/// screen", "here". "Show me when it's done" does not.
pub(super) fn says_here(text: &str) -> bool {
    const PLAIN: [&str; 4] = [
        "on my screen",
        "on the screen",
        "in front of me",
        "let me watch",
    ];
    place::clauses(text)
        .iter()
        .any(|c| names(c, &PLAIN) || ends_here(c))
}

/// Whether the "this", "that", "these" or "those" at `i` of a clause points at
/// something. `begins`: at anything; else only at a thing on a screen, since
/// "this one" may be one we asked about. `seeks`: he looks something up or
/// fetches it, so "this July" and "that hardware store" say which.
fn points(w: &[String], i: usize, begins: bool, seeks: bool) -> bool {
    let next = at(w, i + 1);
    let next = next.strip_suffix("'s").unwrap_or(next);
    let one = next.strip_suffix('s').unwrap_or(next);
    let thing = is(one, &THINGS) || begins && is(one, &NAMED_THINGS);
    let alone = next.is_empty() || is(next, &COUNTS) || is(next, &AFTER_THIS);
    // "One of those robot vacuums".
    let kind = i >= 2 && at(w, i - 1) == "of" && is(at(w, i - 2), &["one", "some"]);
    let anything = begins && !is(next, &TIMES) && (alone || !seeks && !kind);
    match at(w, i) {
        "this" | "these" => thing || anything,
        "those" => thing || anything && !is(next, &["who", "that", "which"]),
        "that" => {
            let before = i.checked_sub(1).map_or("", |b| at(w, b));
            let pointed = before.is_empty() || is(before, &BEFORE_THAT) || is(before, &REQUESTS);
            pointed && !is(next, &JOINED) && !is(next, &TIMES) && (thing || anything)
        }
        _ => false,
    }
}

/// Whether `text`, an answer that begins like a request, goes on with the one
/// it answers: it has no object of its own ("yes, and download it", "get the
/// newest one", "yes, please download").
pub(super) fn goes_on(text: &str) -> bool {
    const BACK: [&str; 9] = [
        "it",
        "them",
        "one",
        "ones",
        "version",
        "release",
        "edition",
        "file",
        "installer",
    ];
    words(text)
        .iter()
        .find(|w| {
            !(is(w, &AROUND_IT) || is(w, &REQUESTS) || is(w, &YES) || is(w, &PICKS) || *w == "the")
                || is(w, &BACK)
        })
        .is_none_or(|w| is(w, &BACK))
}

/// Whether `text` is about what he has in front of him.
pub(super) fn speaks_of_what_he_sees(text: &str, begins: bool) -> bool {
    let acts = orders(text)
        .iter()
        .any(|t| ACTS.iter().any(|p| find(t, p) == Some(0)));
    let w = words(text);
    let named = [
        "from the page",
        "on the page",
        "current page",
        "current tab",
        "current window",
    ]
    .iter()
    .any(|p| has(&w, p));
    // "Download it": nothing he said tells what.
    let unexplained = || {
        w.iter()
            .position(|w| is(w, &["it", "them"]))
            .is_some_and(|i| {
                let known = |w: &String| is(w, &AROUND_IT) || is(w, &REQUESTS) || is(w, &YES);
                i > 0 && w[..i].iter().all(known)
            })
    };
    let seeks = seeks(text);
    let pointed = place::clauses(text)
        .iter()
        .any(|c| (0..c.len()).any(|i| points(c, i, begins, seeks)));
    acts || named || pointed || begins && unexplained()
}
