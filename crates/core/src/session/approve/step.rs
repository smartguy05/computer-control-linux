//! The action words that approve one step ("yes, buy it" for a purchase), so an
//! answer naming some other action ("yes, delete it") is not a yes for it.

use super::words::{NEUTRAL, VERBS};
use crate::action::risk::{Danger, danger};
use crate::action::{Action, ActionKind};
use crate::session::question::is_submit_after_typing;

/// The words that mean the same as a High-risk step's own action word.
fn synonyms(d: Danger) -> &'static [&'static str] {
    match d {
        Danger::Purchase => &["buy", "purchase", "order", "pay"],
        Danger::Payment => &["pay"],
        Danger::Money => &["send", "transfer", "wire", "pay"],
        Danger::Deletion => &["delete", "remove", "erase"],
        Danger::Software => &["install", "run"],
        Danger::RemoteAccess => &["allow", "accept"],
    }
}

/// The action words that approve `action` (`previous` is the step before it),
/// for [`super::interpret_for`]. Always "continue", "confirm" and "approve".
/// A High-risk step adds only the words for its danger ("buy", "purchase",
/// "order", "pay" for a purchase), never other verbs its wording happens to
/// hold. A Normal step adds the action words its `message` and `say` name
/// ("Click Send" → "send"), "type" and "enter" for typing, and "send" and
/// "submit" for the Enter that submits what was typed.
pub fn step_verbs(action: &Action, previous: Option<&Action>) -> Vec<&'static str> {
    let mut verbs: Vec<&'static str> = NEUTRAL.to_vec();
    if let Some(d) = danger(action, previous) {
        verbs.extend(synonyms(d));
        return verbs;
    }
    let wording = [&action.message, &action.say]
        .into_iter()
        .flatten()
        .map(|s| s.to_lowercase())
        .collect::<Vec<_>>()
        .join("\n");
    let named = wording
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|w| VERBS.iter().find(|v| **v == w).copied());
    verbs.extend(named);
    if action.action == ActionKind::Type {
        verbs.extend(["type", "enter"]);
    }
    if is_submit_after_typing(action, previous) {
        verbs.extend(["send", "submit"]);
    }
    verbs.sort_unstable();
    verbs.dedup();
    verbs
}
