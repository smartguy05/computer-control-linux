//! What a step fetches, from its wording ([`fetch_of`]). The wording is the
//! model's and is all a click is judged by, so a word for downloading or
//! saving counts wherever it is a verb or a button's label, and not where the
//! clause only looks, or names a page, a folder or a download already there.

use super::link::saves_when_opened;
use super::{DOWNLOAD_REASON, KEEP_REASON, SAVE_REASON};
use crate::action::risk::fetching::clauses::clauses;
use crate::action::risk::fetching::lists::{DETERMINERS, DOWNLOAD_PLACES, DOWNLOADED_THINGS, is};
use crate::action::risk::fetching::{act, is_quiet, skip_determiner};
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

/// Verbs that look or wait: nothing in their clause is fetched.
const LOOKING: &[&str] = &[
    "find",
    "finding",
    "look",
    "looking",
    "search",
    "searching",
    "browse",
    "browsing",
    "scroll",
    "scrolling",
    "go",
    "going",
    "read",
    "reading",
    "check",
    "checking",
    "show",
    "showing",
    "see",
    "view",
    "wait",
    "waiting",
    "verify",
    "verifying",
    "locate",
];
/// Verbs that end a download.
const STOPPING: &[&str] = &[
    "cancel", "pause", "stop", "remove", "clear", "dismiss", "close", "hide", "discard", "abort",
];
/// Verbs that begin the download named after them.
const STARTING: &[&str] = &[
    "start", "starts", "begin", "begins", "resume", "retry", "continue", "confirm", "accept",
    "allow", "approve",
];
/// What a click on "the download …" presses.
const CONTROLS: &[&str] = &["link", "button", "icon", "arrow"];
/// Words after "download" that speak about one, beside [`DOWNLOADED_THINGS`].
const ABOUT_ONE: &[&str] = &[
    "has",
    "is",
    "was",
    "will",
    "should",
    "speed",
    "size",
    "instructions",
    "information",
    "info",
    "queue",
    "started",
    "failed",
];
const NOT: &[&str] = &["don't", "not", "without", "never"];
/// What "save" is about when it is no file.
const NO_FILE: &[&str] = &[
    "settings",
    "setting",
    "preferences",
    "options",
    "changes",
    "password",
    "passwords",
    "login",
    "contact",
    "event",
    "appointment",
    "reminder",
    "alarm",
    "profile",
    "address",
    "money",
    "time",
    "later",
];
/// Words after "save" that make it the dialog's name.
const SAVE_DIALOG: &[&str] = &["dialog", "dialogue", "window", "box", "location"];
/// How browsers name a download they warn about, and going on with it.
const WARNED: &[&str] = &[
    "anyway",
    "allow",
    "allows",
    "dangerous",
    "unsafe",
    "suspicious",
    "insecure",
    "unverified",
    "unsigned",
    "untrusted",
    "unwanted",
    "uncommon",
    "commonly",
    "blocked",
    "unblock",
    "harmful",
    "malicious",
    "infected",
    "virus",
    "malware",
    "warning",
    "warnings",
    "ignore",
    "bypass",
    "override",
    "trust",
    "regardless",
    "despite",
    "keep",
];
/// What "Keep …" keeps when the browser asks about a file.
const KEPT: &[&str] = &["button", "file", "download", "installer", "anyway"];
/// Files that hold no program, by their endings and by name: "Keep
/// report.pdf". Not archives or disc images.
const ORDINARY: &[&str] = &[
    "pdf",
    "txt",
    "csv",
    "jpg",
    "jpeg",
    "png",
    "gif",
    "webp",
    "mp3",
    "mp4",
    "docx",
    "xlsx",
    "pptx",
    "odt",
    "ods",
    "odp",
    "epub",
    "picture",
    "photo",
    "document",
    "spreadsheet",
    "song",
];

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
                return Some(Fetch::Save);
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

fn by_words(w: &str) -> Option<Fetch> {
    let all = clauses(w);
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
    if (0..words.len()).any(|i| saves_at(words, i)) {
        return Some(Fetch::Save);
    }
    let [keep, rest @ ..] = skip_determiner(words) else {
        return None;
    };
    if keep != "keep" && keep != "keeping" {
        return None;
    }
    let ordinary = w
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| is(ORDINARY, word));
    let asked_about = rest.iter().any(|w| is(KEPT, w))
        || matches!(rest, [] | [_]) && rest.iter().all(|w| is(&["it", "this", "that"], w))
        || names_a_file(w);
    if ordinary {
        Some(Fetch::Save)
    } else {
        asked_about.then_some(Fetch::Flagged)
    }
}

/// A word of `w` has a file's ending ("archive.zip").
fn names_a_file(w: &str) -> bool {
    w.split_whitespace().any(|t| {
        t.trim_matches(|c: char| !c.is_alphanumeric())
            .rsplit_once('.')
            .is_some_and(|(stem, ext)| {
                !stem.is_empty()
                    && ext.chars().all(|c| c.is_ascii_alphanumeric())
                    && ext.chars().any(|c| c.is_ascii_alphabetic())
            })
    })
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
    if thing && !control || refused(before) {
        return false;
    }
    // "Here is the download": one that is there, not a button.
    let named = before.len() > 1 && before.last().is_some_and(|d| is(DETERMINERS, d));
    !named || control || before.iter().any(|w| is(STARTING, w) || is(CONTROLS, w))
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
