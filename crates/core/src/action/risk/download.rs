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
mod step;

use super::level::{self, Danger};
use super::{Step, fetching, remote, review_reason};
use crate::action::{Action, ActionKind};
pub use link::is_file_link;
pub(crate) use step::{Fetch, fetch_of};

/// What his own words for this task allow without another question. The
/// default allows nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Consent {
    /// He asked for a download.
    pub download: bool,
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
    let covered = consent.download
        && fetch != Fetch::Flagged
        && !remote::in_step(action)
        && !steps.iter().any(|s| remote::in_step(s.action));
    match held {
        Some(_) if covered && only_the_program_s_name_holds(action, previous) => None,
        None if !covered => Some(fetch.reason().into()),
        held => held,
    }
}

/// Whether `action`, a step that downloads, is held for nothing but the name
/// of a program's file ("Download setup.exe"): with every such name taken for
/// "the installer", all of its wording only fetches.
fn only_the_program_s_name_holds(action: &Action, previous: Option<&Action>) -> bool {
    let presses_only = match action.action {
        // A double click opens what is under it.
        ActionKind::Click => action.double != Some(true),
        ActionKind::Key => {
            fetching::is_quiet(&super::chord_parts(action))
                && previous.is_none_or(|p| p.action != ActionKind::Type)
        }
        _ => false,
    };
    presses_only
        && review_reason(action, previous).is_none()
        && level::danger(action, previous) == Some(Danger::Software)
        && level::only_fetches_a_program(action)
}

/// What the log calls the rule that gave `reason`, when it is one of these.
pub(super) fn cause_of(reason: &str) -> Option<&'static str> {
    match reason {
        DOWNLOAD_REASON | SAVE_REASON => Some(DOWNLOAD_CAUSE),
        KEEP_REASON => Some(KEEP_CAUSE),
        _ => None,
    }
}
