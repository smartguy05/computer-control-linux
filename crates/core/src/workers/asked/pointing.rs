//! Whether words are about his screen: they name it ("on my screen", "open
//! …", "show me …"), or speak of what is on it ("this page", "click …").

use super::answer::REQUESTS;
use super::whereabouts::tasks;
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
/// "Shops that are cheap and open late".
const OPEN_FOR_BUSINESS: [&str; 7] = ["late", "now", "until", "till", "today", "at", "on"];
/// What a "this" or "that" on his screen is.
const THINGS: [&str; 26] = [
    "page", "site", "website", "window", "tab", "button", "link", "file", "document", "article",
    "picture", "image", "photo", "video", "app", "program", "email", "message", "result", "screen",
    "text", "table", "form", "map", "folder", "error",
];
/// "This morning's news" is about a time.
const TIMES: [&str; 32] = [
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
    "june",
    "december",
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

/// Whether `text` says to do it where he sees it.
pub(super) fn names_his_screen(text: &str) -> bool {
    place::clauses(text).iter().any(|c| {
        let shown = |t: &&[String]| {
            let shows = SHOWS.iter().any(|p| find(t, p) == Some(0));
            shows && !(at(t, 0) == "open" && is(at(t, 1), &OPEN_FOR_BUSINESS))
        };
        let refused = |p: &&&str| {
            let i = find(c, p).unwrap_or(0);
            c[..i].iter().any(|w| place::denies(w))
        };
        SCREEN.iter().filter(|p| has(c, p)).any(|p| !refused(&p))
            || ends_here(c)
            || tasks(c).iter().any(shown)
    })
}

/// Whether the "this", "that", "these" or "those" at `i` points at something.
/// `begins`: at anything; else only at a thing on a screen, since "this one"
/// may be one we asked about.
fn points(w: &[String], i: usize, begins: bool) -> bool {
    let next = at(w, i + 1);
    let next = next.strip_suffix("'s").unwrap_or(next);
    let thing = is(next.strip_suffix('s').unwrap_or(next), &THINGS);
    match at(w, i) {
        "this" | "these" => thing || begins && !is(next, &TIMES),
        "those" => thing || begins && !is(next, &["who", "that", "which"]),
        "that" => {
            let before = i.checked_sub(1).map_or("", |b| at(w, b));
            let pointed = before.is_empty() || is(before, &BEFORE_THAT) || is(before, &REQUESTS);
            pointed && !is(next, &JOINED) && !is(next, &TIMES) && (thing || begins)
        }
        _ => false,
    }
}

/// Whether `text` is about what he has in front of him.
pub(super) fn speaks_of_what_he_sees(text: &str, begins: bool) -> bool {
    let acts = place::clauses(text)
        .iter()
        .flat_map(|c| tasks(c))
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
            .is_some_and(|i| i > 0 && w[..i].iter().all(|w| is(w, &AROUND_IT) || is(w, &REQUESTS)))
    };
    acts || named || (0..w.len()).any(|i| points(&w, i, begins)) || begins && unexplained()
}

/// Whether `text` says, and says only, to do on his screen what we just took
/// to the background ("no, do it here").
pub(in crate::workers) fn brings_here(text: &str) -> bool {
    const PLACES: [&str; 11] = [
        "here",
        "over here",
        "on my screen",
        "on the screen",
        "in the foreground",
        "in front of me",
        "where i can see",
        "let me watch",
        "i want to watch",
        "not in the background",
        "don't do it in the background",
    ];
    const AROUND: [&str; 26] = [
        "do", "run", "bring", "move", "it", "that", "this", "no", "nope", "please", "okay", "ok",
        "actually", "wait", "instead", "just", "sorry", "thanks", "can", "could", "you", "i",
        "want", "rather", "now", "right",
    ];
    let w = words(text);
    let (mut i, mut placed) = (0, false);
    while i < w.len() {
        let longest = PLACES
            .iter()
            .filter(|p| find(&w[i..], p) == Some(0))
            .map(|p| p.split(' ').count())
            .max();
        match longest {
            Some(n) => {
                placed = true;
                i += n;
            }
            None if is(&w[i], &AROUND) => i += 1,
            None => return false,
        }
    }
    placed
}
