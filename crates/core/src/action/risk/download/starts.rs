//! Whether a step begins a download, for telling him when that is done
//! (`crate::transfer::starts`): wider than what is asked about
//! ([`super::downloads`]). It allows nothing and holds nothing.

use super::lists::{LOOKING, STOPPING};
use super::{fetch_of, link};
use crate::action::risk::fetching::lists::is;
use crate::action::risk::{chord_parts, level};
use crate::action::{Action, ActionKind};

/// Whether `action` begins a download or a save: what [`fetch_of`] says, a
/// click on a link named by its file, or Enter on a command that is said to
/// download.
pub(crate) fn begins_download(action: &Action) -> bool {
    if fetch_of(action, None).is_some() {
        return true;
    }
    let wording = level::wording(action);
    let mut words = wording
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()));
    let presses = words
        .clone()
        .next()
        .is_some_and(|w| is(&["click", "press", "tap", "follow"], w));
    if words.clone().next().is_some_and(|w| is(LOOKING, w))
        || words.clone().any(|w| is(STOPPING, w))
    {
        return false;
    }
    match action.action {
        ActionKind::Click => presses && words.any(link::is_saved_name),
        ActionKind::Key => {
            let chord = chord_parts(action);
            let enter = matches!(chord.as_slice(), [k] if is(&["return", "enter", "kp_enter"], k));
            enter && words.any(|w| is(&["download", "downloading"], w) || link::is_saved_name(w))
        }
        _ => false,
    }
}
