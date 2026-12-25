//! What the model is told to flag with `"review": true`: steps with a
//! consequence outside the task's own files, and never the ones that only
//! look, open, search or verify (the owner's report, 2026-12-23). The flag is
//! always honoured, so every place that explains it must say both halves.

use super::SystemPrompt;
use crate::session::live::{declarations, live_instructions};

/// Every one of these is flagged.
const FLAGGED: &[&str] = &[
    "send",
    "submit",
    "buy",
    "pay",
    "delete",
    "overwrite",
    "install",
    "run a program",
    "sign in",
    "sign out",
    "share",
    "change settings",
    "grant or allow access",
    // The list is never complete.
    "anything else hard to undo",
];

/// None of these is, "even with a typed command".
const NOT_FLAGGED: &[&str] = &[
    "open",
    "folder",
    "navigat",
    "search",
    "scroll",
    "read",
    "list",
    "checksum",
    "typed command",
];

/// `text` tells what to flag and, in a sentence starting "Never", what not to.
fn says_both(place: &str, text: &str) {
    let lower = text.to_lowercase();
    let rule = lower
        .lines()
        .find(|l| l.contains("review") && l.contains("overwrite"))
        .unwrap_or_else(|| panic!("{place}: no rule for review names overwriting: {text}"));
    let (flag, never) = rule
        .split_once("never ")
        .unwrap_or_else(|| panic!("{place}: it never says what not to flag: {rule}"));
    for w in FLAGGED {
        assert!(flag.contains(w), "{place}: {w:?} is not flagged: {rule}");
    }
    for w in NOT_FLAGGED {
        assert!(never.contains(w), "{place}: {w:?} is not let go: {rule}");
    }
}

fn prompt(background: bool) -> String {
    SystemPrompt {
        screen: true,
        control: true,
        background,
        ..SystemPrompt::default()
    }
    .render()
}

#[test]
fn the_control_prompt_flags_only_consequences() {
    says_both("control", &prompt(false));
    // The background rules come after it and "take priority".
    says_both("background", include_str!("templates/background.md"));
}

#[test]
fn saving_the_requested_download_is_not_flagged_but_running_it_is() {
    let text = include_str!("templates/background.md").to_lowercase();
    let rule = text
        .lines()
        .find(|l| l.contains("\"review\":true"))
        .expect("the background rules explain review");
    let (_, never) = rule.split_once("never ").expect("what not to flag");
    assert!(never.contains("download"), "{rule}");
    assert!(text.contains("never running something you downloaded"));
}

#[test]
fn live_voice_flags_only_consequences() {
    says_both("live", &live_instructions(true, &[], "now", "", false));
    let act = &declarations(&[])[1]["parameters"]["properties"]["review"];
    let help = act["description"].as_str().unwrap();
    says_both("live schema", &format!("review: {help}"));
}

/// The documented contract is the prompt's.
#[test]
fn the_actions_document_says_the_same() {
    let doc = include_str!("../../../../docs/ACTIONS.md");
    let at = doc
        .find("Any input action may carry `\"review\": true`")
        .unwrap();
    let paragraph = doc[at..].split("\n\n").next().unwrap().replace('\n', " ");
    says_both("ACTIONS.md", &paragraph);
}

/// The app asks about a download he did not ask for, from his own words
/// (`risk::with_consent`). A flag always asks, so the model must not add one.
#[test]
fn a_download_is_left_to_the_app_everywhere() {
    let act = &declarations(&[])[1]["parameters"]["properties"]["review"];
    let schema = format!("review: {}", act["description"].as_str().unwrap());
    for (place, text) in [
        ("control", prompt(false)),
        ("background", include_str!("templates/background.md").into()),
        ("live", live_instructions(true, &[], "now", "", false)),
        ("live schema", schema),
    ] {
        let lower = text.to_lowercase();
        let rule = lower
            .lines()
            .find(|l| l.contains("review") && l.contains("overwrite"))
            .unwrap_or_else(|| panic!("{place}: no rule for review"));
        let (flag, never) = rule.split_once("never ").expect("what not to flag");
        assert!(never.contains("download"), "{place}: {rule}");
        assert!(!flag.contains("download"), "{place}: {rule}");
    }
}
