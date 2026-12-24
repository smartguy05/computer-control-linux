//! Wording that names a program's file and runs nothing, so that naming it is
//! not [`super::Danger::Software`] ([`harmless`]). Two ways, clause by clause:
//!
//! * it names the file itself and only looks for it, fetches it or checks on it
//!   ("Download the FreeBSD installer", [`only_fetches`]): the clause must
//!   start with a verb from [`FETCHING`] and hold no word for acting;
//! * it names the file only for what a page, a list, a link or a download is
//!   about ("Open the installer downloads", `about.rs`), whatever the verb,
//!   unless a word in it acts.
//!
//! The honest limit: the wording is the model's and is all a click is judged
//! by. The list of acting words cannot be complete.
//! The rules are fixed by `fetching_tests.rs`, `fetching_edge_tests.rs`,
//! `fetching_doubt_tests.rs` and `fetching_things_tests.rs`.

mod about;
mod acting;
pub(super) mod clauses;
pub(super) mod lists;

use super::words::PROGRAMS;
pub(super) use about::presses_its_link;
use acting::ACTING;
use clauses::clauses;
use lists::*;

/// Whether nothing in wording that names a program's file acts on it.
pub(super) fn harmless(w: &str) -> bool {
    only_fetches(w) || about::only_names_places(w)
}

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
pub(super) fn act(words: &[String]) -> &[String] {
    let announced = ANNOUNCING
        .iter()
        .find(|a| words.len() >= a.len() && a.iter().zip(words).all(|(a, w)| a == w))
        .map_or(0, |a| a.len());
    let words = &words[announced..];
    let pointed = words.iter().take_while(|w| is(POINTING, w)).count();
    &words[pointed..]
}

pub(super) fn skip_determiner(words: &[String]) -> &[String] {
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
    let verb = plain(verb);
    let rest = match verb {
        // "Click Download notification": the downloaded file, not the verb.
        "download" if rest.first().is_some_and(|w| is(DOWNLOADED_THINGS, w)) => return false,
        // "Check the desktop shortcut" ticks a box.
        "check" if !checks_on(rest) => return false,
        "show" | "see" => rest,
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
    if goes && !goes_to_a_known_place(rest) {
        return false;
    }
    !rest.iter().enumerate().any(|(i, w)| {
        let after = &rest[i + 1..];
        let last = i.checked_sub(1).map_or(verb, |l| &rest[l]);
        match w.as_str() {
            // "Find it", "whether it has finished"; "it" elsewhere is what a
            // verb this list does not know acts on ("to authorise it").
            "it" | "them" => !is(FETCHING, last) && !is(&["if", "whether", "that", "for"], last),
            "to" => !(goes && i == 0) && !leads_nowhere_else(last, after),
            "into" | "onto" => !is_a_usual_folder(after),
            w => is(ACTING, w) || w.ends_with("ing") && !is(HARMLESS_ING, w),
        }
    })
}

/// A leading verb without its "-ing" ("Downloading the installer." in `say`).
fn plain(verb: &str) -> &str {
    LEADING_ING
        .iter()
        .find(|(ing, _)| *ing == verb)
        .map_or(verb, |(_, plain)| plain)
}

/// Whether the words after "check" make it looking at a download, not ticking.
fn checks_on(rest: &[String]) -> bool {
    rest.first().is_some_and(|w| is(CHECKING_THAT, w)) || rest.iter().any(|w| is(CHECKED, w))
}

/// For the words after "go", "browse" and "scroll": whether they stay clear of
/// a setup wizard's steps and, after "to", name a website, a page for downloads or the
/// Downloads folder.
fn goes_to_a_known_place(rest: &[String]) -> bool {
    if rest.iter().any(|w| is(WIZARD_STEPS, w)) {
        return false;
    }
    let [to, place @ ..] = rest else {
        return true;
    };
    if to != "to" {
        return true;
    }
    let place = skip_determiner(place);
    let end = place.iter().position(|w| is(PREPOSITIONS, w));
    match &place[..end.unwrap_or(place.len())] {
        [.., before, last] if is(&["download", "downloads"], before) => is(DOWNLOAD_PLACES, last),
        [.., before, last] if before == "installer" => {
            is(&["page", "pages", "image", "images"], last)
        }
        [.., before, last] if before == "search" => last == "results",
        [.., last] => is(&["downloads", "site", "website"], last) || is(SITE_ENDS, last),
        [] => false,
    }
}

/// Whether "to" between `last` and `after` names a usual folder, another fetch
/// or what a link is for, not a purpose or some other place ("to the Downloads
/// folder", "to download it"; not "to run it", "to the Startup folder").
fn leads_nowhere_else(last: &str, after: &[String]) -> bool {
    after.first().is_some_and(|next| {
        is(FETCHING, next) || is(&["link", "links"], last) && is(DETERMINERS, next)
    }) || is_a_usual_folder(after)
}

/// Whether `words` start with a folder that runs nothing kept in it.
fn is_a_usual_folder(words: &[String]) -> bool {
    match skip_determiner(words) {
        [d, folder, ..] if d == "download" => is(&["folder", "directory"], folder),
        [place, ..] => is(PLACES, place),
        [] => false,
    }
}

/// `w` with every name of a program's file taken for "installer", so that
/// [`only_fetches`] judges the words around it ("download setup.exe"). A name
/// with more after it in the same word is left alone.
pub(super) fn with_programs_unnamed(w: &str) -> String {
    let ends_in_one = |t: &str| {
        PROGRAMS
            .iter()
            .chain(OTHER_PROGRAMS)
            .any(|p| t.len() > p.len() && t.ends_with(p))
    };
    let mut out = String::with_capacity(w.len());
    for line in w.lines() {
        for token in line.split_whitespace() {
            let marks = |c: char| !c.is_alphanumeric();
            let core = token.trim_matches(marks);
            let address = core.contains("://") && names_program_anywhere(core);
            // Two names in one word ("a.exe,b.exe") are no name.
            let plain = !core.contains(|c| ",;:!?".contains(c)) || core.contains("://");
            if (ends_in_one(core) || address) && plain {
                let after = &token[token.trim_end_matches(marks).len()..];
                out.push_str("installer");
                out.push_str(after);
            } else {
                out.push_str(token);
            }
            out.push(' ');
        }
        out.push('\n');
    }
    out
}

/// Whether a program's file ending is anywhere in `w`, also inside an address
/// ("https://example.com/setup.exe?dl=1").
pub(super) fn names_program_anywhere(w: &str) -> bool {
    PROGRAMS.iter().chain(OTHER_PROGRAMS).any(|p| {
        w.match_indices(p).any(|(i, _)| {
            let after = w[i + p.len()..].chars().next();
            after.is_none_or(|c| !c.is_alphanumeric())
        })
    })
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
