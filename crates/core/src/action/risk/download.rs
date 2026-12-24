//! A step that downloads or saves a file, and whether he already said yes to it.
//!
//! The owner's rule (2026-12-23): "if I specifically asked to download a file I
//! have already given implicit consent. I should only be asked if I haven't
//! given that consent". The consent comes from his own words only
//! ([`crate::workers::Asked::consent`]), never from a step's wording, a page, a
//! tool or a memory. It covers downloading and nothing after it: opening,
//! running, installing, keeping a flagged file and remote access ask as before.
//! The rules are fixed by `download_tests.rs`.

mod link;
mod lists;
mod starts;
mod step;

use super::level::{self, Danger};
use super::{Step, fetching, remote, review_reason};
use crate::action::{Action, ActionKind};
pub use link::is_file_link;
pub(crate) use link::is_typed_file_link;
pub(crate) use starts::begins_download;
pub(crate) use step::{Fetch, fetch_of};

/// What his own words for this task allow without another question. The
/// default allows nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Consent {
    /// He asked for a download.
    pub download: bool,
    /// What he asked for is a program ("install VLC", "the installer"), so its
    /// file may be fetched too. Means nothing without `download`.
    pub program: bool,
}

impl Consent {
    /// He asked for a program's file, or for one that may be.
    pub const PROGRAM: Self = Self {
        download: true,
        program: true,
    };
    /// He asked for an ordinary file: never a program's.
    pub const FILE: Self = Self {
        download: true,
        program: false,
    };
    /// He asked for no download.
    pub const NONE: Self = Self {
        download: false,
        program: false,
    };
}

/// Why a step that downloads is held, shown on the card.
pub const DOWNLOAD_REASON: &str = "This will download a file.";
/// Why a step that saves a file is held, shown on the card.
pub const SAVE_REASON: &str = "This will save a file.";
/// Why a step that may go past the browser's warning is held, whatever he said.
pub const KEEP_REASON: &str = "The browser may have warned about this file.";
/// What the log calls this rule ([`super::review_cause`]).
pub const DOWNLOAD_CAUSE: &str = "a download his request did not ask for";
/// The same for [`KEEP_REASON`].
pub const KEEP_CAUSE: &str = "a file the browser may have warned about";

/// Whether `action` downloads or saves a file, from its wording or, for Enter
/// in the address bar, what was typed, or an `open` tool step's own link.
/// Finding, going to a page, and checking on a download do not.
pub fn downloads(action: &Action, previous: Option<&Action>) -> bool {
    fetch_of(action, previous).is_some()
}

/// Whether `action` gets a tool that lets someone else use the computer: its
/// own words or link name one, or the loop knows it from his request or a step
/// before ([`Action::lets_in`]).
pub(super) fn gets_remote_access(action: &Action, previous: Option<&Action>) -> bool {
    fetch_of(action, previous).is_some() && (action.lets_in || remote::in_step(action))
}

/// Whether the step after `steps` gets such a tool, though its own words may
/// not say so ("Click Download" on the page of one).
pub fn fetches_remote_access(action: &Action, steps: &[Step<'_>]) -> bool {
    let previous = steps.last().map(|s| s.action);
    gets_remote_access(action, previous)
        || fetch_of(action, previous).is_some() && steps.iter().any(|s| remote::in_step(s.action))
}

/// Whether `action` is the `open` tool on the link of a program's file.
pub(super) fn opens_a_program_s_link(action: &Action) -> bool {
    action.action == ActionKind::Tool
        && fetch_of(action, None).is_some()
        && names_a_program(action, None)
}

/// Whether what `action` fetches is a program's file, by any name in its
/// words, its link or the address typed before it.
fn names_a_program(action: &Action, previous: Option<&Action>) -> bool {
    let target = action.args.as_ref().and_then(|a| a["target"].as_str());
    let typed = previous
        .filter(|p| action.action == ActionKind::Key && p.action == ActionKind::Type)
        .and_then(|p| p.text.as_deref());
    [target, typed]
        .into_iter()
        .flatten()
        .map(str::to_lowercase)
        .chain([level::wording(action)])
        .any(|w| fetching::names_program_anywhere(&w))
}

/// Why `action` is reviewed under `confirm = "risky"`, all rules counted:
/// `held` is what the other rules say ([`super::risky_review_after`] or
/// [`super::risky_review`]), `steps` what the turn did before it, `consent`
/// what his words allow.
pub fn with_consent(
    held: Option<String>,
    action: &Action,
    steps: &[Step<'_>],
    consent: Consent,
) -> Option<String> {
    let previous = steps.last().map(|s| s.action);
    let Some(fetch) = fetch_of(action, previous) else {
        return held;
    };
    // His words never cover a remote-access tool (SPEC §5.4), also when only
    // an earlier step of the turn names it.
    if fetches_remote_access(action, steps) {
        let d = Danger::RemoteAccess;
        let worse = level::danger(action, previous).is_some_and(|o| o.severity() > d.severity());
        return held
            .filter(|_| worse)
            .or_else(|| Some(level::high_reason(action, d)));
    }
    let covered = consent.download
        && fetch != Fetch::Flagged
        && (consent.program || !names_a_program(action, previous));
    match held {
        Some(_)
            if covered
                && (only_the_program_s_name_holds(action, previous)
                    || only_a_word_for_the_file_holds(action, previous)) =>
        {
            None
        }
        None if !covered => Some(fetch.reason().into()),
        held => held,
    }
}

/// Whether `action`, a step that downloads, is held for nothing but the name
/// of a program's file ("Download setup.exe"): with every such name taken for
/// "the installer", all of its wording only fetches.
fn only_the_program_s_name_holds(action: &Action, previous: Option<&Action>) -> bool {
    review_reason(action, previous).is_none()
        && level::danger(action, previous) == Some(Danger::Software)
        && match action.action {
            ActionKind::Tool => true,
            _ => presses_only(action, previous) && level::only_fetches_a_program(action),
        }
}

/// Whether `action` presses what its words say and opens nothing by itself.
fn presses_only(action: &Action, previous: Option<&Action>) -> bool {
    match action.action {
        // A double click opens what is under it.
        ActionKind::Click => action.double != Some(true),
        ActionKind::Key => {
            fetching::is_quiet(&super::chord_parts(action))
                && previous.is_none_or(|p| p.action != ActionKind::Type)
        }
        _ => false,
    }
}

/// Risky words that are also what a file may be about: "the invoice for order
/// 1234", "the blog post", "in raw format".
const ALSO_NOUNS: &[&str] = &["order", "post", "format", "share", "transfer", "checkout"];

/// Whether `action` is held for nothing but a risky word that names the file:
/// without those words nothing holds it, every clause starts by downloading or
/// saving, and no such word acts on anything.
fn only_a_word_for_the_file_holds(action: &Action, previous: Option<&Action>) -> bool {
    let mut bare = action.clone();
    for text in [&mut bare.message, &mut bare.say].into_iter().flatten() {
        *text = text.to_lowercase();
        for noun in ALSO_NOUNS {
            *text = super::without_word(text, noun);
        }
    }
    presses_only(action, previous)
        && review_reason(&bare, previous).is_none()
        && level::danger(&bare, previous).is_none()
        && fetching::clauses::clauses(&level::wording(action))
            .iter()
            .all(|c| step::only_fetches_what_it_names(&c.words, ALSO_NOUNS))
}

/// What the log calls the rule that gave `reason`, when it is one of these.
pub(super) fn cause_of(reason: &str) -> Option<&'static str> {
    match reason {
        DOWNLOAD_REASON | SAVE_REASON => Some(DOWNLOAD_CAUSE),
        KEEP_REASON => Some(KEEP_CAUSE),
        _ => None,
    }
}
