//! Whether words ask for a download, or refuse it (the owner's rule,
//! 2026-12-23: only a download he asked for himself runs without a question).
//!
//! Closed when in doubt: a verb counts only where he tells us to do it ("…
//! and download it", "can you get me the ISO", "I want to save this file"),
//! never in a question, in somebody else's words ("the website says to
//! download …") or as a noun ("the download page"). A verb for more than
//! files ("get", "save", "put") needs a file after it. At worst he is asked.

use super::place::{OFFERS, clauses, turned_down};
use super::{QUESTIONS, has};

/// Told to someone else, or told by one: nothing after it is his request.
const OTHERS: &[&str] = &[
    "tell", "told", "ask", "asked", "asks", "says", "said", "say", "saying", "remind", "type",
    "how", "he", "she", "they",
];
/// Words a request's verb may follow directly.
const BEFORE: &[&str] = &[
    "and",
    "then",
    "also",
    "just",
    "please",
    "now",
    "ahead",
    "so",
    "first",
    "instead",
    "hey",
    "hi",
    "okay",
    "ok",
    "yes",
    "yeah",
    "sure",
    "alright",
    "quickly",
    "simply",
    "kindly",
    // After a time or a place: "tonight at 7 download …".
    "background",
    "tonight",
    "tomorrow",
    "later",
    "today",
    "morning",
    "afternoon",
    "evening",
    "night",
    "noon",
    "midnight",
    "am",
    "pm",
    "o'clock",
    "minutes",
    "hours",
    "hour",
];
/// "You" after one of these is asked to do it.
const ASKING: &[&str] = &["can", "could", "would", "will"];
/// What "to" may follow.
const WISHES: &[&str] = &[
    "want to",
    "like to",
    "love to",
    "need to",
    "want you to",
    "like you to",
    "need you to",
    "have you to",
    "forget to",
    "remember to",
    "sure to",
];
/// Words after "download" that make it a place or a fact.
const NOUN: &[&str] = &[
    "page", "pages", "link", "links", "folder", "button", "speed", "size", "manager", "managers",
    "progress", "history", "settings", "site",
];
/// Files, as he may call them.
const FILES: &[&str] = &[
    "file",
    "files",
    "iso",
    "isos",
    "pdf",
    "pdfs",
    "zip",
    "img",
    "exe",
    "msi",
    "deb",
    "dmg",
    "appimage",
    "installer",
    "installers",
    "document",
    "documents",
    "picture",
    "pictures",
    "photo",
    "photos",
    "image",
    "images",
    "attachment",
    "attachments",
    "ebook",
    "epub",
    "manual",
    "docx",
    "xlsx",
    "csv",
    "mp3",
    "mp4",
    "jpg",
    "png",
    "app",
    "program",
    "software",
];
const THESE: &[&str] = &["it", "this", "that", "them", "these", "those"];
/// What may follow "save it".
const AFTER_IT: &[&str] = &[
    "to",
    "in",
    "into",
    "on",
    "as",
    "for",
    "from",
    "please",
    "now",
    "and",
    "then",
    "too",
    "there",
    "somewhere",
];

fn is(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// The words at `after` up to the next "and".
fn object(after: &[String]) -> &[String] {
    let end = after.iter().position(|w| w == "and" || w == "then");
    let words = &after[..end.unwrap_or(after.len())];
    match words {
        [me, rest @ ..] if me == "me" || me == "us" => rest,
        _ => words,
    }
}

fn is_it(object: &[String]) -> bool {
    object.first().is_some_and(|w| is(THESE, w)) && object.get(1).is_none_or(|w| is(AFTER_IT, w))
}

fn names_a_file(object: &[String]) -> bool {
    object.iter().any(|w| is(FILES, w))
}

/// Whether the verb at `i` of `w` is about a download, whoever is to do it.
fn fetches_at(w: &[String], i: usize) -> bool {
    let rest = object(&w[i + 1..]);
    let next = rest.first().map_or("", String::as_str);
    let last = i.checked_sub(1).map_or("", |l| w[l].as_str());
    match w[i].as_str() {
        "download" => !is(NOUN, next),
        "downloading" => is(&["start", "begin", "without", "not", "stop"], last),
        "install" => true,
        "save" => is_it(rest) || names_a_file(rest),
        // Not "get rid of the file", "get to the document".
        "get" | "fetch" | "grab" => {
            !is(
                &["rid", "to", "into", "back", "out", "in", "on", "up"],
                next,
            ) && names_a_file(rest)
        }
        "put" => {
            let downloads = rest.iter().position(|w| w == "downloads").or_else(|| {
                rest.windows(2)
                    .position(|p| p[0] == "download" && p[1] == "folder")
            });
            (is_it(rest) || names_a_file(rest)) && downloads.is_some_and(|at| at > 1)
        }
        _ => false,
    }
}

/// Whether the words before a verb make it a request of his.
fn he_asks(before: &[String]) -> bool {
    let Some((last, earlier)) = before.split_last() else {
        return true;
    };
    match last.as_str() {
        "you" => earlier.last().is_some_and(|w| is(ASKING, w)),
        "can" => earlier.last().is_some_and(|w| w == "you"),
        "to" => WISHES.iter().any(|wish| {
            let n = wish.split(' ').count();
            before.len() >= n && before[before.len() - n..].join(" ") == *wish
        }),
        "start" | "begin" => he_asks(earlier),
        last => is(BEFORE, last) || last.chars().all(|c| c.is_ascii_digit() || c == ':'),
    }
}

/// What the verb at `i` says about a download.
fn verb(w: &[String], i: usize) -> Option<bool> {
    let before = &w[..i];
    if matches!(w[i].as_str(), "download" | "downloads") && ends_one(before) {
        return Some(false);
    }
    if !fetches_at(w, i) {
        return None;
    }
    if turned_down(before) {
        // "Don't install anything" is no word about the download.
        return (w[i] != "install").then_some(false);
    }
    let asks_about = before.first().is_some_and(|f| is(&QUESTIONS, f));
    let others = before.iter().any(|w| is(OTHERS, w))
        // "The program he told me about": somebody else's idea.
        || w[i..].iter().any(|w| is(&["he", "she", "told", "says", "said"], w));
    (!asks_about && !others && he_asks(before)).then_some(true)
}

/// "Stop the download", "cancel that download".
fn ends_one(before: &[String]) -> bool {
    let near = &before[before.len().saturating_sub(2)..];
    near.iter()
        .any(|w| is(&["stop", "cancel", "abort", "pause"], w))
        && !near.iter().any(|w| w == "and" || w == "to")
}

/// Whether `text` asks for a download (`Some(true)`) or refuses one
/// (`Some(false)`). Its last word on it counts.
pub(super) fn download(text: &str) -> Option<bool> {
    clauses(text)
        .iter()
        .rev()
        .find_map(|c| (0..c.len()).rev().find_map(|i| verb(c, i)))
}

/// Whether our `question` offers one: a yes to "download it or only show it?"
/// or to a question about something else says nothing.
pub(super) fn offers_download(question: &str) -> bool {
    let all = clauses(question);
    let Some(w) = all.last() else {
        return false;
    };
    if has(w, "or") {
        return false;
    }
    (0..w.len()).any(|i| {
        let before = &w[..i];
        let offered = OFFERS.iter().any(|offer| {
            let n = offer.split(' ').count();
            before
                .windows(n)
                .position(|p| p.join(" ") == *offer)
                .is_some_and(|at| match &before[at + n..] {
                    [] => true,
                    [.., last] => is(&["to", "and", "then", "just", "also"], last),
                })
        });
        offered && fetches_at(w, i) && !turned_down(before)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_he_wants_is_told_from_what_is_said_about_it() {
        for (text, wants) in [
            (
                "find out which version is the latest and download it",
                Some(true),
            ),
            ("start downloading the ISO", Some(true)),
            ("see if you can download the manual", Some(true)),
            ("save report.pdf", Some(true)),
            ("write a letter and save it", Some(true)),
            ("get rid of the file", None),
            ("how do I find and download files", None),
            ("he said I need to download it", None),
            ("get me the program he told me about", None),
            ("the caller wants me to download it", None),
            ("save this time for me", None),
            ("put it on my desktop", None),
            ("cancel that download", Some(false)),
        ] {
            assert_eq!(download(text), wants, "{text}");
        }
    }

    #[test]
    fn an_offer_may_have_a_step_before_it() {
        assert!(offers_download(
            "Shall I find the newest one and download it?"
        ));
        assert!(!offers_download("Shall I not download it?"));
        assert!(!offers_download("Should I read the download page?"));
    }
}
