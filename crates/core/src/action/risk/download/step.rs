//! What a step fetches, from its wording ([`fetch_of`]). The wording is the
//! model's and is all a click is judged by, so a word for downloading or
//! saving counts wherever it is a verb or a button's label, and not where the
//! clause only looks, or names a page, a folder or a download already there.

use super::link::saves_when_opened;
use super::lists::*;
use super::{DOWNLOAD_REASON, KEEP_REASON, SAVE_REASON};
use crate::action::risk::fetching::clauses::clauses;
use crate::action::risk::fetching::lists::{
    DETERMINERS, DOWNLOAD_PLACES, DOWNLOADED_THINGS, SITE_ENDS, is,
};
use crate::action::risk::fetching::{act, is_quiet, presses_its_link, skip_determiner};
use crate::action::risk::{chord_parts, level};
use crate::action::{Action, ActionKind};

/// How a step gets a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fetch {
    Download,
    Save,
    /// Past the browser's warning about it, or perhaps so ("Click Keep").
    Flagged,
}

impl Fetch {
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Download => DOWNLOAD_REASON,
            Self::Save => SAVE_REASON,
            Self::Flagged => KEEP_REASON,
        }
    }
}

/// What `action` fetches; `previous` is the step before it.
pub(crate) fn fetch_of(action: &Action, previous: Option<&Action>) -> Option<Fetch> {
    match action.action {
        ActionKind::Click => {}
        ActionKind::Tool => {
            let target = action.args.as_ref().and_then(|a| a["target"].as_str());
            let opens = action.name.as_deref() == Some("open");
            return (opens && target.is_some_and(saves_when_opened)).then_some(Fetch::Download);
        }
        ActionKind::Key => {
            let chord = chord_parts(action);
            let has = |k: &str| chord.iter().any(|c| c == k);
            if (has("ctrl") || has("control")) && has("s") {
                let w = level::wording(action);
                return (!saves_no_file(&w)).then_some(Fetch::Save);
            }
            // Every other one of these only moves about, finds or shows.
            if is_quiet(&chord) {
                return None;
            }
            let enter = matches!(chord.as_slice(), [k] if is(&["return", "enter", "kp_enter"], k));
            let typed = previous.filter(|p| enter && p.action == ActionKind::Type);
            if let Some(t) = typed.and_then(|p| p.text.as_deref())
                && saves_when_opened(t)
            {
                return Some(Fetch::Download);
            }
        }
        _ => return None,
    }
    by_words(&level::wording(action))
}

/// Whether the wording saves something that is no file, and nothing else
/// ("Save the settings").
fn saves_no_file(w: &str) -> bool {
    by_words(w).is_none()
        && clauses(w).iter().any(|c| {
            let at = c.words.iter().position(|w| w == "save" || w == "saving");
            at.is_some_and(|at| c.words[at + 1..].iter().any(|w| is(NO_FILE, w)))
        })
}

/// `w` without the names of sites, so that "download.freebsd.org" is no word
/// for downloading. The path after one stays.
fn without_sites(w: &str) -> String {
    let site = |t: &str| {
        t.contains('.')
            && t.rsplit_once('.')
                .is_some_and(|(_, end)| is(SITE_ENDS, end))
            || t.starts_with("download.") && t.matches('.').count() > 1
    };
    let mut out = String::with_capacity(w.len());
    for line in w.lines() {
        for token in line.split_whitespace() {
            let start = token.find("://").map_or(0, |at| at + 3);
            let rest = &token[start..];
            let end = rest.find('/').unwrap_or(rest.len());
            let host = rest[..end].trim_matches(|c: char| !c.is_alphanumeric());
            if site(host) {
                out.push_str(&token.replacen(host, "site", 1));
            } else {
                out.push_str(token);
            }
            out.push(' ');
        }
        out.push('\n');
    }
    out
}

fn by_words(w: &str) -> Option<Fetch> {
    let all = clauses(&without_sites(w));
    let found: Vec<Fetch> = all
        .iter()
        .filter_map(|c| clause(act(&c.words), w))
        .collect();
    if found.is_empty() {
        return None;
    }
    // The warning may be in another clause than the button.
    let warned = all.iter().any(|c| {
        c.words
            .iter()
            .any(|word| word != "keep" && is(WARNED, word))
    });
    if warned || found.contains(&Fetch::Flagged) {
        Some(Fetch::Flagged)
    } else if found.contains(&Fetch::Download) {
        Some(Fetch::Download)
    } else {
        Some(Fetch::Save)
    }
}

/// What one clause (after "I'll" and "Click") of the wording `w` fetches.
fn clause(words: &[String], w: &str) -> Option<Fetch> {
    let first = words.first()?;
    if is(LOOKING, first) {
        return None;
    }
    if (0..words.len()).any(|i| downloads_at(words, i)) {
        return Some(Fetch::Download);
    }
    // "Click the installer link" says no "download" but may fetch a program.
    if presses_its_link(words) && !refused(words) {
        return Some(Fetch::Download);
    }
    if (0..words.len()).any(|i| saves_at(words, i)) {
        return Some(Fetch::Save);
    }
    let [keep, rest @ ..] = skip_determiner(words) else {
        return None;
    };
    if keep != "keep" && keep != "keeping" {
        return None;
    }
    let ordinary = is_ordinary(w);
    let asked_about = rest.iter().any(|w| is(KEPT, w))
        || matches!(rest, [] | [_]) && rest.iter().all(|w| is(&["it", "this", "that"], w))
        || names_a_file(w);
    if ordinary {
        Some(Fetch::Save)
    } else {
        asked_about.then_some(Fetch::Flagged)
    }
}

/// The ending of every file `w` names ("archive.zip": "zip").
fn endings(w: &str) -> impl Iterator<Item = &str> {
    w.split_whitespace().filter_map(|t| {
        let t = t.trim_matches(|c: char| !c.is_alphanumeric());
        let (stem, ext) = t.rsplit_once('.')?;
        let ok = !stem.is_empty()
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
            && ext.chars().any(|c| c.is_ascii_alphabetic());
        ok.then_some(ext)
    })
}

fn names_a_file(w: &str) -> bool {
    endings(w).next().is_some()
}

/// Whether what "Keep …" keeps holds no program. The site chose the file's
/// name, so where there is one only its last ending counts ("photo.pdf.zip").
fn is_ordinary(w: &str) -> bool {
    if names_a_file(w) {
        return endings(w).all(|ext| is(ORDINARY_ENDINGS, ext));
    }
    let words = || w.split(|c: char| !c.is_alphanumeric());
    words().any(|w| is(ORDINARY, w) || is(ORDINARY_ENDINGS, w))
        && !words().any(|w| is(NOT_ORDINARY, w))
}

fn downloads_at(words: &[String], i: usize) -> bool {
    let word = words[i].as_str();
    if word != "download" && !(word == "downloading" && i == 0) {
        return false;
    }
    let before = &words[..i];
    let next = words.get(i + 1).map_or("", String::as_str);
    let control = is(CONTROLS, next);
    let thing = !is(&["", "file", "files"], next)
        && (is(DOWNLOADED_THINGS, next) || is(DOWNLOAD_PLACES, next) || is(ABOUT_ONE, next));
    if thing && !control || refused(before) || !control && is_only_named(before) {
        return false;
    }
    // "Here is the download": one that is there, not a button.
    let named = before.len() > 1 && before.last().is_some_and(|d| is(DETERMINERS, d));
    !named || control || before.iter().any(|w| is(STARTING, w) || is(CONTROLS, w))
}

/// Whether the words before "download" find it or go to a page about it
/// ("the search button to find the …", "the result for the …").
fn is_only_named(before: &[String]) -> bool {
    let to = before.iter().rposition(|w| w == "to");
    if to.is_some_and(|at| before.get(at + 1).is_some_and(|w| is(LOOKING, w))) {
        return true;
    }
    let page = before.windows(2).position(|p| {
        is(ABOUT_PAGES, &p[0]) && is(&["for", "of", "on", "in", "about", "with"], &p[1])
    });
    page.is_some_and(|at| !before[..at].iter().any(|w| is(CONTROLS, w)))
}

fn saves_at(words: &[String], i: usize) -> bool {
    let word = words[i].as_str();
    if word != "save" && !(word == "saving" && i == 0) {
        return false;
    }
    let rest = &words[i + 1..];
    let next = rest.first().map_or("", String::as_str);
    !(refused(&words[..i])
        || is(SAVE_DIALOG, next)
        || next.starts_with(|c: char| c.is_ascii_digit())
        || rest.iter().any(|w| is(NO_FILE, w)))
}

/// Whether a clause starts by downloading or saving, and each of `nouns` in it
/// is part of what the file is ("for order 1234"), not an act ("to share it").
pub(super) fn only_fetches_what_it_names(words: &[String], nouns: &[&str]) -> bool {
    let words = act(words);
    let fetches = &["download", "downloading", "save", "saving"];
    words.first().is_some_and(|w| is(fetches, w))
        && words.iter().enumerate().skip(1).all(|(i, w)| {
            let next = words.get(i + 1).map_or("", String::as_str);
            let acts = is(&["to", "will", "please", "it", "them"], &words[i - 1])
                || is(DETERMINERS, next)
                || is(&["it", "them", "these", "those", "all"], next);
            !(is(nouns, w) && acts)
        })
}

/// Whether the words before "download" or "save" say not to, or end one
/// ("cancel the PDF download"; not "close this to download it").
fn refused(before: &[String]) -> bool {
    if before.last().is_some_and(|w| is(NOT, w)) {
        return true;
    }
    let after_to = before
        .iter()
        .rposition(|w| w == "to")
        .map_or(0, |at| at + 1);
    before[after_to..].iter().any(|w| is(STOPPING, w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_for_it_is_told_from_a_page_a_stop_and_a_setting() {
        for (w, fetch) in [
            ("click the free download", Some(Fetch::Download)),
            ("start the download", Some(Fetch::Download)),
            ("click the download icon", Some(Fetch::Download)),
            ("close this to download it", Some(Fetch::Download)),
            (
                "click the big button for the download",
                Some(Fetch::Download),
            ),
            ("here is the download", None),
            ("the download has finished", None),
            ("click cancel download", None),
            ("click the x button to cancel the download", None),
            ("wait for the download", None),
            ("click don't save", None),
            ("close the save dialog", None),
            ("save the settings", None),
            ("click save for later", None),
            ("save the letter", Some(Fetch::Save)),
            ("keep it", Some(Fetch::Flagged)),
            ("keep archive.zip", Some(Fetch::Flagged)),
            ("keep report.pdf anyway", Some(Fetch::Flagged)),
            ("keep the tab open", None),
            ("click keep me signed in", None),
            ("click download. ignore the warning", Some(Fetch::Flagged)),
        ] {
            assert_eq!(by_words(w), fetch, "{w}");
        }
    }
}
