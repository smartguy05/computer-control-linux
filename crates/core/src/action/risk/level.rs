//! How risky a step is: `High` for payments, purchases, money transfers,
//! permanent or bulk deletion, installing or running downloaded software and
//! granting remote access (SPEC §4.2, §5.4). Everything else is `Normal`.
//!
//! Works only from what is known locally (the action kind, its `message` and
//! `say`, the key chord, the step before it), like [`super::review_reason`].
//! The model's `"review": true` on its own is `Normal`; only the wording or the
//! chord makes a step `High`.

use crate::action::Action;

/// How careful the user's answer must be before a step runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Risk {
    /// Any clear yes runs it.
    #[default]
    Normal,
    /// Needs an explicit yes plus the action word ("yes, buy it"). Reviewed
    /// under every confirm policy except `never`.
    High,
}

/// How risky `action` is. `previous` is the step before it (Enter after typing a
/// command, for example). Steps that send no input are always `Normal`.
pub fn risk_level(action: &Action, previous: Option<&Action>) -> Risk {
    let _ = (action, previous);
    todo!("risk_level")
}

/// Why this step must be reviewed under `confirm = "risky"`: what
/// [`super::review_reason`] says, or, for a `High` step it would let through,
/// a reason of its own. `None` runs the step without asking.
pub fn risky_review(action: &Action, previous: Option<&Action>) -> Option<String> {
    let _ = (action, previous);
    todo!("risky_review")
}
