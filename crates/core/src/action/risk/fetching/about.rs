//! Wording that names a program's file only for what a page, a list, a link or
//! a download is about ("Open the installer downloads"), under any verb that
//! does nothing to a file. What makes a step High is what it does to the file:
//! naming the file itself ("Open the installer from the downloads page"), a
//! word for acting ([`ACTING`]), a setup wizard's step or a flagged download.
//!
//! The nouns are a closed list and the verbs are not: the model finds a new
//! harmless verb every day, but "the installer" with nothing after it that
//! makes it a place is the file. Fixed by `fetching_things_tests.rs`.

use super::acting::ACTING;
use super::clauses::clauses;
use super::lists::*;
use super::{act, fetches, opens_a_download, skip_determiner};
use crate::action::risk::words::SOFTWARE_FILES;

/// What an installer's page, list or link is: opening one runs nothing.
const PLACES_ABOUT: &[&str] = &[
    "area",
    "article",
    "catalog",
    "changelog",
    "checksum",
    "checksums",
    "column",
    "details",
    "directory",
    "docs",
    "documentation",
    "downloads",
    "editions",
    "builds",
    "faq",
    "folder",
    "guide",
    "hash",
    "hashes",
    "heading",
    "help",
    "history",
    "images",
    "index",
    "info",
    "information",
    "instructions",
    "isos",
    "link",
    "links",
    "list",
    "manual",
    "menu",
    "mirror",
    "mirrors",
    "notes",
    "page",
    "pages",
    "progress",
    "releases",
    "requirements",
    "results",
    "section",
    "sections",
    "signature",
    "signatures",
    "site",
    "size",
    "status",
    "tab",
    "table",
    "variants",
    "versions",
    "website",
];

/// Words between the file's name and such a place ("installer release notes").
/// The last one named may be the file itself, so only looking at it is let go.
const BETWEEN: &[&str] = &[
    "build", "disc", "download", "dvd", "edition", "image", "img", "iso", "release", "variant",
    "version",
];

/// What after a place makes it a file again ("the installer downloads file").
const FILE_AGAIN: &[&str] = &[
    "app", "file", "files", "icon", "item", "items", "package", "program", "row",
];

/// Verbs that only look, whatever they look at.
const LOOKERS: &[&str] = &[
    "browse", "check", "compare", "find", "locate", "look", "read", "scroll", "search", "see",
    "show", "view", "visit",
];

/// Acting words that do nothing to the file as a clause's first verb, when what
/// follows is a place. "Start" is only for a download ([`STARTING`]).
const LEADING: &[&str] = &["open", "read", "switch", "use", "view"];
const STARTING: &[&str] = &["begin", "restart", "start"];

/// Acting words that are harmless later in a clause about a place ("to read
/// the installer notes", "the installer page to choose the version").
const LATER: &[&str] = &[
    "choose", "option", "options", "read", "select", "updates", "use", "view",
];

/// Verbs as `say` tells them, beside [`LEADING_ING`]. Any other is an act.
const SAID: &[(&str, &str)] = &[
    ("beginning", "begin"),
    ("choosing", "choose"),
    ("clicking", "click"),
    ("closing", "close"),
    ("comparing", "compare"),
    ("expanding", "expand"),
    ("going", "go"),
    ("opening", "open"),
    ("reading", "read"),
    ("returning", "return"),
    ("scrolling", "scroll"),
    ("selecting", "select"),
    ("showing", "show"),
    ("starting", "start"),
    ("switching", "switch"),
    ("viewing", "view"),
    ("visiting", "visit"),
    ("waiting", "wait"),
];

/// "-ing" words that describe a page, beside [`HARMLESS_ING`].
const DESCRIBING: &[&str] = &["containing", "including", "listing", "showing"];

/// What one mention of a program's file names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Names {
    /// The file itself.
    File,
    /// A download, an image or a version of it: perhaps the file.
    Perhaps,
    /// A page, a list, a link or facts about it.
    Place,
}

/// Whether every program's file that `w` names is named only for a place, and
/// no clause of it acts on a file, a warning or a setup wizard.
pub(super) fn only_names_places(w: &str) -> bool {
    let all = clauses(w);
    let mentions = |c: &[String]| mentions(c).len();
    !opens_a_download(w)
        && all.iter().any(|c| mentions(&c.words) > 0)
        && all.iter().all(|c| {
            if mentions(&c.words) > 0 {
                fetches(&c.words) || about_a_place(&c.words)
            } else {
                fetches(&c.words) || touches_no_file(&c.words)
            }
        })
}

/// Whether a clause (after "Click") is about the link of a program's file itself
/// ("the installer link", "the link to the installer ISO"), which may fetch it;
/// not a link to a page about it.
pub(in super::super) fn presses_its_link(words: &[String]) -> bool {
    mentions(words).iter().any(|&(start, end)| {
        let run = place_words(&words[end..]);
        let (link, its) = match run.split_last() {
            Some((last, its)) if last == "link" => (true, its),
            _ => (names_a_link(&words[..start]), run),
        };
        link && its.iter().all(|w| is(BETWEEN, w))
    })
}

/// Whether `before` ends in "link to the …".
fn names_a_link(before: &[String]) -> bool {
    let at = before.iter().rposition(|w| is(&["to", "for"], w));
    at.is_some_and(|at| at > 0 && before[at - 1] == "link")
}

/// The words right after a file's name that say what of it is meant.
fn place_words(after: &[String]) -> &[String] {
    let run = after
        .iter()
        .take_while(|w| is(PLACES_ABOUT, w) || is(BETWEEN, w))
        .count();
    &after[..run]
}

/// Where `words` name a program's file: the start and the end of each.
fn mentions(words: &[String]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let named = SOFTWARE_FILES
            .iter()
            .filter_map(|name| {
                let name: Vec<&str> = name.split(' ').collect();
                let here = words.get(at..at + name.len())?;
                let same = |(w, n): (&String, &&str)| w.strip_suffix("'s").unwrap_or(w) == *n;
                here.iter().zip(&name).all(same).then_some(name.len())
            })
            .max();
        if let Some(len) = named {
            found.push((at, at + len));
        }
        at += named.unwrap_or(1);
    }
    found
}

/// What the mention from `start` to `end` names, by the words around it.
fn names(words: &[String], (start, end): (usize, usize)) -> Names {
    let after = &words[end..];
    let run = place_words(after);
    let file_again = after.get(run.len()).is_some_and(|w| is(FILE_AGAIN, w));
    match run.last().map(String::as_str) {
        _ if file_again => Names::File,
        Some(last) if is(PLACES_ABOUT, last) => Names::Place,
        _ if follows_a_place(&words[..start]) => Names::Place,
        Some(_) => Names::Perhaps,
        None => Names::File,
    }
}

/// Whether `before` ends in a place and a word that says what it is about
/// ("the page for the", "the folder with the FreeBSD 15.2").
fn follows_a_place(before: &[String]) -> bool {
    let about = &["for", "of", "about", "with", "to"];
    let Some(at) = before
        .iter()
        .rposition(|w| is(PREPOSITIONS, w) || w == "about")
    else {
        return false;
    };
    let place = at.checked_sub(1).map_or("", |p| before[p].as_str());
    is(about, &before[at]) && is(PLACES_ABOUT, place)
}

fn plain(verb: &str) -> &str {
    let said = SAID.iter().chain(LEADING_ING).find(|(ing, _)| *ing == verb);
    said.map_or(verb, |(_, plain)| plain)
}

/// Whether a clause that names a program's file names only places about it, and
/// nothing in it acts.
fn about_a_place(words: &[String]) -> bool {
    let words = act(words);
    let Some((verb, rest)) = words.split_first() else {
        return false;
    };
    let verb = plain(verb);
    let starts = is(STARTING, verb);
    let all_places = mentions(words).iter().all(|&(start, end)| {
        let last = words.get(end).map_or("", String::as_str);
        if starts {
            // "Start the installer download", "start the download of the …".
            let of = start >= 2 && words[..start].windows(2).any(|p| p == ["download", "of"]);
            return last == "download" || of;
        }
        match names(words, (start, end)) {
            Names::Place => !turns_a_wizard_s_page(words),
            Names::Perhaps => is(LOOKERS, verb),
            Names::File => false,
        }
    });
    // "Click Open on the installer page" presses a button of that name.
    let presses = rest.first().is_none_or(|w| is(PREPOSITIONS, w)) && verb == "open";
    all_places && !presses && !acts(verb, rest)
}

/// Whether a clause beside one about a place does nothing to a file either:
/// "scroll to the amd64 section", not "open it" or "open the file".
fn touches_no_file(words: &[String]) -> bool {
    let words = act(words);
    let Some((verb, rest)) = words.split_first() else {
        return false;
    };
    let verb = plain(verb);
    let opens = is(LEADING, verb) && !is(LOOKERS, verb);
    let target = skip_determiner(rest);
    let a_file = |w: &String| is(FILE_AGAIN, w) || is(BETWEEN, w);
    let to_a_place = rest.iter().any(|w| is(PLACES_ABOUT, w)) && !target.iter().any(a_file);
    let named = is(DETERMINERS, verb) && rest.iter().any(a_file);
    !named && (!opens || to_a_place) && !is(STARTING, verb) && !acts(verb, rest)
}

/// Whether `verb` or a word of `rest` acts on a file, answers a dialog or ticks
/// a box.
fn acts(verb: &str, rest: &[String]) -> bool {
    let leads = is(LEADING, verb) || is(STARTING, verb);
    if is(ACTING, verb) && !leads || is(&["it", "them"], verb) || verb.ends_with("ing") {
        return true;
    }
    rest.iter().enumerate().any(|(i, w)| {
        let last = i.checked_sub(1).map_or(verb, |l| &rest[l]);
        match w.as_str() {
            // "Look at it", "whether it is there"; else what the verb acts on.
            "it" | "them" => {
                !is(LOOKERS, last) && !is(&["if", "whether", "that", "for", "about", "at"], last)
            }
            // "Wait for the page to load".
            "load" => verb != "wait",
            w if is(LATER, w) => false,
            w => is(ACTING, w) || w.ends_with("ing") && !describes(w),
        }
    })
}

fn describes(ing: &str) -> bool {
    is(HARMLESS_ING, ing) || is(DESCRIBING, ing)
}

/// "The final page of the installer" is a step of its wizard; "the last
/// installer releases" are not.
fn turns_a_wizard_s_page(words: &[String]) -> bool {
    words.iter().any(|w| is(WIZARD_STEPS, w))
        && words
            .iter()
            .any(|w| is(&["page", "pages", "section", "tab"], w))
}
