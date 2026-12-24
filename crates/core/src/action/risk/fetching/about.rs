//! Wording that names a program's file only for what a page, a list, a link or
//! a download is about ("Open the installer downloads"), under any verb that
//! does nothing to a file. What makes a step High is what it does to the file:
//! naming the file itself ("Open the installer from the downloads page"), a
//! word for acting ([`ACTING`]), a setup wizard's step or a flagged download.
//!
//! The nouns are a closed list and the verbs are not: the model finds a new
//! harmless verb every day, but "the installer" with nothing after it that
//! makes it a place is the file. So is anything else a click is made on that is
//! no place itself, with the installer named only to say where it is ("Open the
//! file in the installer folder", "Click Upgrade on the installer page"): what
//! is clicked must be a place too ([`is_on_a_place`]).
//! Fixed by `fetching_things_tests.rs` and `fetching_object_tests.rs`.

mod lists;

use super::acting::ACTING;
use super::clauses::{Clause, clauses};
use super::lists::*;
use super::{act, describes as is_a_description, fetches, opens_a_download, skip_determiner};
use crate::action::risk::words::SOFTWARE_FILES;
use lists::*;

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
    let web = all.iter().any(|c| c.words.iter().any(|w| is(WEB, w)))
        && !all
            .iter()
            .any(|c| c.words.iter().any(|w| is(FILE_LISTS, w)));
    !opens_a_download(w)
        && !presses_a_link_in_downloads(&all)
        && all.iter().any(|c| mentions(&c.words) > 0)
        && all.iter().enumerate().all(|(i, c)| {
            if fetches(&c.words) {
                true
            } else if mentions(&c.words) > 0 {
                about_a_place(&c.words) && is_on_a_place(&c.words, web)
            } else {
                // "… for Intel | and AMD computers".
                i > 0 && c.in_list && c.words.iter().all(|w| is_a_description(w))
                    || touches_no_file(&c.words) && is_on_a_place(&c.words, web)
            }
        })
}

/// Whether what a clause opens or clicks is a place itself: its words up to the
/// first preposition name one. "The file in the installer folder", "Upgrade on
/// the installer page" and a name this list does not know are not. `web`: the
/// wording is about a web page, where a version may be picked.
fn is_on_a_place(words: &[String], web: bool) -> bool {
    let bare = without_announcing(words);
    let clause = act(words);
    let pressed = clause.len() < bare.len();
    let Some((first, rest)) = clause.split_first() else {
        return false;
    };
    let verb = plain(first);
    if is(ONLY_LOOK, verb) || is(STARTING, verb) {
        return true;
    }
    // "Click the details on …" has no verb of its own, "Click Upgrade" may
    // have one or be a label: only opening is known to be a verb.
    let object = if pressed && !is(LEADING, verb) {
        clause
    } else {
        rest
    };
    // "… to choose the version": what is done there is judged the same way.
    let then = object
        .windows(2)
        .position(|p| p[0] == "to" && is(LATER, &p[1]));
    let later = then.is_none_or(|at| {
        let on = skip_determiner(&object[at + 2..]);
        on.is_empty() || names_a_place(&object[at + 2..], web)
    });
    let to_nothing = object.first().is_none_or(|w| is(PREPOSITIONS, w));
    later && (to_nothing && !pressed || names_a_place(object, web))
}

/// The words after "I'll", with "click" still there.
fn without_announcing(words: &[String]) -> &[String] {
    let announced = ANNOUNCING
        .iter()
        .find(|a| words.len() >= a.len() && a.iter().zip(words).all(|(a, w)| a == w));
    &words[announced.map_or(0, |a| a.len())..]
}

/// Whether `object`, up to its first preposition, is a place or, on a `web`
/// page, which version is meant.
fn names_a_place(object: &[String], web: bool) -> bool {
    let end = object
        .iter()
        .position(|w| is(PREPOSITIONS, w) || w == "about");
    let phrase = &object[..end.unwrap_or(object.len())];
    let adverbs = phrase.iter().take_while(|w| is(ADVERBS, w)).count();
    let phrase = skip_determiner(&phrase[adverbs..]);
    if !mentions(phrase).is_empty() {
        // What it names of the file is `about_a_place`'s to judge.
        return true;
    }
    let Some(head) = phrase.last() else {
        // "Go back to the installer page".
        return adverbs > 0 && end.is_some();
    };
    let place = is(PLACES_ABOUT, head) && (web || !is(SEVERAL_FILES, head));
    let which = |w: &String| is(PICKS, w) || is_a_description(w) && !is(BETWEEN, w);
    place || web && phrase.iter().all(which)
}

/// Whether a clause presses a link while the wording says it is in the browser's
/// downloads: there a file's name is a link, and pressing it runs the file.
fn presses_a_link_in_downloads(all: &[Clause]) -> bool {
    all.iter().enumerate().any(|(i, c)| {
        let words = act(&c.words);
        let only_looks = words.first().is_some_and(|v| is(ONLY_LOOK, plain(v)));
        let Some(at) = words.iter().position(|w| is(&["link", "links"], w)) else {
            return false;
        };
        // "The link to the installer downloads" goes to a page.
        let after = &words[at + 1..];
        let target = usize::from(after.first().is_some_and(|w| is(&["to", "for"], w)));
        let next = after[target..].iter().position(|w| is(PREPOSITIONS, w));
        let place = match (target, next) {
            (0, _) => after,
            (_, Some(next)) => &after[target + next..],
            (_, None) => &[],
        };
        let others = all.iter().enumerate().filter(|(o, _)| *o != i);
        !only_looks
            && (in_downloads(place)
                // "From the downloads list, …"; not "the downloads page link".
                || words[..at].windows(3).any(|p| p[0].starts_with("download") && is(BROWSER_PLACES, &p[1]))
                || words.iter().any(|w| w == "downloaded")
                || others.into_iter().any(|(_, c)| in_downloads(&c.words)))
    })
}

/// Whether `words` name the browser's downloads: its page, list or panel.
fn in_downloads(words: &[String]) -> bool {
    words.iter().any(|w| is(&["downloads", "downloaded"], w))
        || words
            .windows(2)
            .any(|p| p[0] == "download" && is(BROWSER_PLACES, &p[1]))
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
        link && !its.iter().any(|w| is(PLACES_ABOUT, w))
    })
}

/// Whether `before` ends in "link to the …".
fn names_a_link(before: &[String]) -> bool {
    let at = before.iter().rposition(|w| is(&["to", "for"], w));
    at.is_some_and(|at| at > 0 && before[at - 1] == "link")
}

/// The words right after a file's name that say what of it is meant, up to the
/// last that is a place or a download ("AMD64 downloads" of "installer AMD64
/// downloads for …"). Empty when there is none.
fn place_words(after: &[String]) -> &[String] {
    let between = |w: &String| {
        is(PLACES_ABOUT, w)
            || is(BETWEEN, w)
            || is(BEFORE_A_PLACE, w)
            || is_a_description(w)
                && !is(PREPOSITIONS, w)
                && !is(DETERMINERS, w)
                && !is(&["is", "its", "about"], w)
    };
    let run = after.iter().take_while(|w| between(w)).count();
    let run = &after[..run];
    let last = |of: &[&str]| run.iter().rposition(|w| is(of, w)).map_or(0, |at| at + 1);
    &run[..last(PLACES_ABOUT).max(last(BETWEEN))]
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
    // "The installer AMD64 file", "the installer list item".
    let file_again = after[run.len()..]
        .iter()
        .find(|w| !is_a_description(w) || is(PREPOSITIONS, w))
        .is_some_and(|w| is(FILE_AGAIN, w));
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
    if is(SETUP, verb) {
        return true;
    }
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
