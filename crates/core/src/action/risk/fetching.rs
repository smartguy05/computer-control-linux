//! Wording that only looks for, fetches or checks on a program's file ("Download
//! the FreeBSD installer"), which runs nothing: naming the file there is not
//! [`super::Danger::Software`].
//!
//! Closed when in doubt. The wording is the model's and is all a click is judged
//! by, so every clause of it must start with a verb from [`FETCHING`] and
//! hold no word for acting; a clause that cannot be read that way (no verb,
//! another verb, a step after "and") keeps the step High. The list of acting
//! words cannot be complete: it backs up the rule on the first verb.
//! The rules are fixed by `fetching_tests.rs`.

mod clauses;
mod lists;

use clauses::clauses;
use lists::*;

/// Whether wording that names a program's file only looks for it, downloads or
/// saves it, or checks on it, in every clause.
pub(super) fn only_fetches(w: &str) -> bool {
    let all = clauses(w);
    !all.is_empty()
        && all.iter().enumerate().all(|(i, c)| {
            fetches(&c.words) || i > 0 && c.in_list && c.words.iter().all(|w| describes(w))
        })
}

fn describes(word: &str) -> bool {
    is(DESCRIPTION, word) || word.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// The words after "I'll" and "Click".
fn act(words: &[String]) -> &[String] {
    let announced = ANNOUNCING
        .iter()
        .find(|a| words.len() >= a.len() && a.iter().zip(words).all(|(a, w)| a == w))
        .map_or(0, |a| a.len());
    let words = &words[announced..];
    let pointed = words.iter().take_while(|w| is(POINTING, w)).count();
    &words[pointed..]
}

fn skip_determiner(words: &[String]) -> &[String] {
    match words {
        [d, rest @ ..] if is(DETERMINERS, d) => rest,
        _ => words,
    }
}

/// Whether a clause's verb looks or fetches, and nothing after it acts.
fn fetches(words: &[String]) -> bool {
    let words = act(words);
    let Some((verb, rest)) = words.split_first() else {
        return false;
    };
    let rest = match verb.as_str() {
        v if is(FETCHING, v) => rest,
        // "Go ahead" and "go through" are not going somewhere.
        "go" => match rest {
            [back, to, ..] if back == "back" && to == "to" => &rest[1..],
            [to, ..] if to == "to" => rest,
            _ => return false,
        },
        "open" => match after_the_downloads_folder(rest) {
            Some(rest) => rest,
            None => return false,
        },
        // "Click the download link for the installer".
        _ => match skip_determiner(words) {
            [d, control, rest @ ..] if d == "download" && is(&["link", "button"], control) => rest,
            _ => return false,
        },
    };
    let goes = is(&["go", "browse", "scroll"], verb);
    !rest.iter().enumerate().any(|(i, w)| {
        let next = rest.get(i + 1).map(String::as_str);
        let last = i.checked_sub(1).map_or(verb.as_str(), |l| &rest[l]);
        match w.as_str() {
            // "Find it", "whether it has finished"; "it" elsewhere is what a
            // verb this list does not know acts on ("to authorise it").
            "it" | "them" => !is(FETCHING, last) && !is(&["if", "whether", "that", "for"], last),
            "to" => !(goes && i == 0) && !next.is_some_and(leads_nowhere_else),
            w => is(ACTING, w) || w.ends_with("ing") && !is(HARMLESS_ING, w),
        }
    })
}

/// Whether "to" before `next` names a place or another fetch, not a purpose
/// ("to the Downloads folder", "to download it"; not "to run it").
fn leads_nowhere_else(next: &str) -> bool {
    is(DETERMINERS, next) || is(PLACES, next) || is(FETCHING, next)
}

/// For the words after "open": what follows "the Downloads folder" or "the
/// download page", when they open that and nothing else.
fn after_the_downloads_folder(words: &[String]) -> Option<&[String]> {
    let rest = match skip_determiner(words) {
        [d, place, rest @ ..]
            if is(&["download", "downloads"], d) && is(DOWNLOAD_PLACES, place) =>
        {
            rest
        }
        [d, rest @ ..] if d == "downloads" => rest,
        _ => return None,
    };
    rest.first().is_none_or(|w| w == "to").then_some(rest)
}

/// Whether some clause opens a download itself ("Open the download"), not its
/// page or folder.
pub(super) fn opens_a_download(w: &str) -> bool {
    clauses(w).iter().any(|c| match act(&c.words) {
        [open, rest @ ..] if open == "open" => match skip_determiner(rest) {
            [d, next @ ..] if d == "download" => {
                !next.first().is_some_and(|n| is(DOWNLOAD_PLACES, n))
            }
            _ => false,
        },
        _ => false,
    })
}

/// Whether pressing `chord` (its lowercase parts) opens and answers nothing.
pub(super) fn is_quiet(chord: &[String]) -> bool {
    is(QUIET_CHORDS, &chord.join("+").replace("control", "ctrl"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_list_goes_on_without_a_verb() {
        assert!(only_fetches("find it for intel and amd computers"));
        assert!(!only_fetches("find it for intel. amd computers"));
        assert!(!only_fetches("find it for intel.\nand amd computers"));
        assert!(!only_fetches("amd computers"));
        assert!(!only_fetches(""));
    }
}
