//! Which input actions get a review pause under `confirm = "risky"`.
//!
//! The model flags consequential steps with `"review": true` (see the control
//! prompt). These local checks are a backstop for when it forgets.

use super::{Action, ActionKind};

mod commit;
#[cfg(test)]
mod commit_tests;
mod context;
#[cfg(test)]
mod context_tests;
mod download;
#[cfg(test)]
mod download_doubt_tests;
#[cfg(test)]
mod download_tests;
mod fetching;
#[cfg(test)]
mod fetching_doubt_tests;
#[cfg(test)]
mod fetching_edge_tests;
#[cfg(test)]
mod fetching_object_tests;
#[cfg(test)]
mod fetching_tests;
#[cfg(test)]
mod fetching_things_tests;
mod harmless;
// The rule is off on Windows (`harmless::risky_review_in`), where only
// `harmless::windows_tests` applies.
#[cfg(all(test, not(windows)))]
mod harmless_tests;
mod level;
#[cfg(test)]
mod level_tests;
mod money;
mod remote;
mod words;

pub use download::{
    Consent, DOWNLOAD_CAUSE, DOWNLOAD_REASON, KEEP_CAUSE, KEEP_REASON, SAVE_REASON, downloads,
    fetches_remote_access, is_file_link, with_consent,
};
pub(crate) use download::{Fetch, begins_download, fetch_of, is_typed_file_link};
pub use harmless::{Step, risky_review_after, risky_review_in};
pub use level::{Danger, Risk, danger, risk_level, risky_review};
pub(crate) use remote::{in_step as names_one, names_remote_access};

/// A word of `text` names a program or installer file ("AnyDeskSetup.exe").
pub(crate) fn names_a_program(text: &str) -> bool {
    words::names_program(&text.to_lowercase())
}

/// Words in a step's explanation that suggest a hard-to-undo effect.
const RISKY_WORDS: &[&str] = &[
    "send",
    "submit",
    "post",
    "publish",
    "delete",
    "remove",
    "erase",
    "trash",
    "purchase",
    "buy",
    "order",
    "pay",
    "checkout",
    "transfer",
    "uninstall",
    "format",
    "overwrite",
    "reply all",
    "sign out",
    "log out",
    "unsubscribe",
    "cancel subscription",
    "share",
];

fn mentions_risk(message: &str) -> bool {
    RISKY_WORDS.iter().any(|w| mentions_risk_of(message, w))
}

/// `message` holds the risky word `w` as a whole word.
fn mentions_risk_of(message: &str, w: &str) -> bool {
    let m = message.to_lowercase();
    {
        m.match_indices(w).any(|(i, _)| {
            // Whole word: not part of "sender", "posted"-like text inside other words.
            let before = m[..i]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            let after = m[i + w.len()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphabetic());
            before && after
        })
    }
}

/// `message` with every whole word `w` left out.
fn without_word(message: &str, w: &str) -> String {
    message
        .split_inclusive(|c: char| !c.is_alphanumeric())
        .map(|part| {
            let word = part.trim_end_matches(|c: char| !c.is_alphanumeric());
            if word == w { &part[word.len()..] } else { part }
        })
        .collect()
}

/// The risky word in `message`, if any.
fn risky_word(message: &str) -> Option<&'static str> {
    RISKY_WORDS
        .iter()
        .copied()
        .find(|w| mentions_risk_of(message, w))
}

/// Which rule holds a step for review, for the log: a fixed phrase from this
/// module only, never the step's own text (a `message` may quote the screen).
pub fn review_cause(action: &Action, previous: Option<&Action>) -> String {
    if action.review == Some(true) {
        return "the model's flag".into();
    }
    if let Some(d) = level::danger(action, previous) {
        return format!("high risk ({})", d.verb());
    }
    if action.action == ActionKind::Key {
        let parts = chord_parts(action);
        let has = |k: &str| parts.iter().any(|p| p == k);
        if has("return") || has("enter") || has("kp_enter") {
            return "enter after typing".into();
        }
    }
    match action.message.as_deref().and_then(risky_word) {
        Some(w) => format!("the word \"{w}\" in its explanation"),
        None => fetch_of(action, previous)
            .and_then(|f| download::cause_of(f.reason()))
            .unwrap_or("another rule")
            .into(),
    }
}

/// [`review_cause`] of a step held with `reason`: a download is told from the
/// other rules by its own reason, whatever key it is.
pub fn cause_of_review(reason: &str, action: &Action, previous: Option<&Action>) -> String {
    download::cause_of(reason).map_or_else(|| review_cause(action, previous), Into::into)
}

fn chord_parts(action: &Action) -> Vec<String> {
    action
        .text
        .as_deref()
        .unwrap_or("")
        .to_lowercase()
        .split('+')
        .map(|s| s.trim().to_string())
        .collect()
}

/// Why an Enter right after typing is held for review.
pub const SUBMIT_REASON: &str = "Pressing Enter will submit what was just typed.";

/// Why this step deserves a pause, or `None`. `previous` is the step before it.
pub fn review_reason(action: &Action, previous: Option<&Action>) -> Option<String> {
    if !action.action.needs_input() {
        return None;
    }
    if action.review == Some(true) {
        return Some(
            action
                .message
                .clone()
                .unwrap_or_else(|| "This step may be hard to undo.".into()),
        );
    }
    if action.action == ActionKind::Key {
        let parts = chord_parts(action);
        let has = |k: &str| parts.iter().any(|p| p == k);
        if has("shift") && (has("delete") || has("del")) {
            return Some("Permanently delete (skips the trash).".into());
        }
        let enter = has("return") || has("enter") || has("kp_enter");
        let after_typing = previous.is_some_and(|p| p.action == ActionKind::Type);
        if enter && (has("ctrl") || has("control")) {
            return Some("Ctrl+Enter usually sends.".into());
        }
        if enter && after_typing {
            return Some(SUBMIT_REASON.into());
        }
    }
    if matches!(action.action, ActionKind::Click | ActionKind::Key)
        && action.message.as_deref().is_some_and(mentions_risk)
    {
        return action.message.clone();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn model_flag_wins() {
        let click =
            a(r#"{"action":"click","x":0.5,"y":0.5,"review":true,"message":"Send the email"}"#);
        assert_eq!(
            review_reason(&click, None).as_deref(),
            Some("Send the email")
        );
    }

    #[test]
    fn guidance_is_never_reviewed() {
        let p = a(r#"{"action":"point","x":0.5,"y":0.5,"review":true}"#);
        assert_eq!(review_reason(&p, None), None);
    }

    #[test]
    fn enter_after_typing_is_reviewed() {
        let typed = a(r#"{"action":"type","text":"hello"}"#);
        let enter = a(r#"{"action":"key","text":"return"}"#);
        assert!(review_reason(&enter, Some(&typed)).is_some());
        assert!(review_reason(&enter, None).is_none());
        let send = a(r#"{"action":"key","text":"ctrl+Return"}"#);
        assert!(review_reason(&send, None).is_some());
    }

    #[test]
    fn permanent_delete_is_reviewed() {
        assert!(review_reason(&a(r#"{"action":"key","text":"shift+Delete"}"#), None).is_some());
        assert!(review_reason(&a(r#"{"action":"key","text":"Delete"}"#), None).is_none());
    }

    #[test]
    fn risky_words_in_the_explanation() {
        let c = a(r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Send"}"#);
        assert!(review_reason(&c, None).is_some());
        let buy = a(r#"{"action":"click","x":0.5,"y":0.5,"message":"Place order"}"#);
        assert!(review_reason(&buy, None).is_some());
        let safe = a(r#"{"action":"click","x":0.5,"y":0.5,"message":"Open the Sent folder"}"#);
        assert!(review_reason(&safe, None).is_none());
        let safe2 = a(r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the search box"}"#);
        assert!(review_reason(&safe2, None).is_none());
    }

    #[test]
    fn the_log_names_the_rule_and_never_the_text() {
        let flagged = a(r#"{"action":"click","x":0.5,"y":0.5,"review":true,"message":"secret"}"#);
        assert_eq!(review_cause(&flagged, None), "the model's flag");
        let word =
            a(r#"{"action":"click","x":0.5,"y":0.5,"message":"Choose the image format for Bob"}"#);
        assert_eq!(
            review_cause(&word, None),
            "the word \"format\" in its explanation"
        );
        let typed = a(r#"{"action":"type","text":"hello Bob"}"#);
        let enter = a(r#"{"action":"key","text":"return"}"#);
        assert_eq!(review_cause(&enter, Some(&typed)), "enter after typing");
        let install =
            a(r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the installer for Bob"}"#);
        assert_eq!(review_cause(&install, None), "high risk (install)");
    }

    #[test]
    fn typing_is_not_reviewed() {
        let t = a(r#"{"action":"type","text":"delete everything","message":"Type the note"}"#);
        assert!(review_reason(&t, None).is_none());
    }
}
