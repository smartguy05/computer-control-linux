//! A step that downloads or saves a file, and whether he already said yes to it.
//!
//! The owner's rule (2026-12-23): "if I specifically asked to download a file I
//! have already given implicit consent. I should only be asked if I haven't
//! given that consent". The consent comes from his own words only
//! ([`crate::workers::Asked::consent`]), never from a step's wording, a page, a
//! tool or a memory. It covers downloading and nothing after it: opening,
//! running, installing, keeping a flagged file and remote access ask as before.
//! The rules are fixed by `download_tests.rs`.

use super::Step;
use crate::action::Action;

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
/// What the log calls this rule ([`super::review_cause`]).
pub const DOWNLOAD_CAUSE: &str = "a download his request did not ask for";

/// Whether `action` downloads or saves a file, from its wording or, for Enter
/// in the address bar, what was typed. Finding, going to a page, and
/// checking on a download do not.
pub fn downloads(action: &Action, previous: Option<&Action>) -> bool {
    let _ = (action, previous);
    todo!("a step that downloads or saves a file")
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
    let _ = (held, action, steps, consent);
    todo!("ask about a download he did not ask for")
}
