//! Enter right after typing, when the text can only look: a read-only command
//! line ([`readonly::is_read_only`]), a folder's path, the path a download is
//! saved under, or a web address in the browser's address bar. Such an Enter
//! is not held for [`super::SUBMIT_REASON`]; every other reason
//! ([`super::risky_review`]: the model's flag, the wording, the danger of what
//! was typed) still holds it.
//!
//! Decided from the typed text and the turn's own steps only, never from
//! anyone's wording, and closed when in doubt: the text typed last must be all
//! that Enter submits, so the steps before it must show that the line was
//! empty. The rules are fixed by `harmless_tests/`.

use crate::action::Action;
use crate::action::command::readonly::{Local, RealDisk};

/// A step already taken in this turn and the outcome recorded for it ("ok",
/// "ok: Launched Terminal", "skipped by the user; …", "failed: …").
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    pub action: &'a Action,
    pub outcome: &'a str,
}

/// [`super::risky_review`] for a step after all of `steps` (oldest first):
/// what the agent loop asks under `confirm = "risky"`, in the foreground and
/// for a background task alike.
pub fn risky_review_after(action: &Action, steps: &[Step<'_>]) -> Option<String> {
    let home = crate::home::home_dir();
    risky_review_in(
        action,
        steps,
        Local {
            home: home.as_deref(),
            disk: &RealDisk,
        },
    )
}

/// [`risky_review_after`] with the home folder and disk given. Not implemented
/// yet: every Enter after typing asks, as [`super::risky_review`] does.
pub fn risky_review_in(action: &Action, steps: &[Step<'_>], _local: Local<'_>) -> Option<String> {
    super::risky_review(action, steps.last().map(|s| s.action))
}
