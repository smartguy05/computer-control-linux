//! Apps the user has hidden from the model ("sensitive" apps).
//!
//! [`Policy`] is what is hidden and what is allowed for a while. [`regions`] turns
//! a list of windows into the screen areas to blur and to keep input out of. The
//! model has no way to change any of this: allowing an app is done by the user, on
//! a card or in the pill menu.

mod own;
mod policy;
pub mod regions;
#[cfg(test)]
mod tests;

pub use own::{
    ListNeed, OVERLAY_NAME, OWN_WINDOW, OpenElsewhere, PrivateWindow, check_keys, check_point,
};
pub use policy::{AppState, Marked, Policy, Strict, normalize};
pub use regions::{Area, Hidden, HiddenApp, Window};

/// The names in `names` that `request` mentions as whole words (case ignored), so
/// "reply in Signal" asks about Signal and "signalling" does not.
pub fn named_in(request: &str, names: &[String]) -> Vec<String> {
    let text = request.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for name in names {
        let needle = name.trim().to_lowercase();
        if needle.is_empty() || out.contains(name) {
            continue;
        }
        let found = text.match_indices(&needle).any(|(at, m)| {
            let before = text[..at].chars().next_back();
            let after = text[at + m.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        });
        if found {
            out.push(name.clone());
        }
    }
    out
}
