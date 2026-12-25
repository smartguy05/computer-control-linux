//! More of `fetching_tests.rs`: the Downloads folder, verbs no list would think of
//! first, and which keys the rule lets go.

use super::{Risk, risk_level};
use crate::action::{Action, ActionKind};

fn click(message: &str) -> Action {
    Action {
        action: ActionKind::Click,
        x: Some(0.5),
        y: Some(0.5),
        message: Some(message.into()),
        ..Action::default()
    }
}

fn key(chord: &str, message: &str) -> Action {
    Action {
        action: ActionKind::Key,
        text: Some(chord.into()),
        message: Some(message.into()),
        ..Action::default()
    }
}

fn typed(text: &str) -> Action {
    Action {
        action: ActionKind::Type,
        text: Some(text.into()),
        ..Action::default()
    }
}

/// Every message whose risk is not `want`, so one run shows the whole table.
fn wrong(want: Risk, messages: &[&str]) -> Vec<String> {
    messages
        .iter()
        .filter(|m| risk_level(&click(m), None) != want)
        .map(|m| m.to_string())
        .collect()
}

fn all_are(want: Risk, messages: &[&str]) {
    let wrong = wrong(want, messages);
    assert!(wrong.is_empty(), "not {want:?}: {wrong:#?}");
}

/// Opening the folder or page is a way to look, when nothing else is opened.
#[test]
fn opening_the_downloads_folder_to_look_is_normal() {
    all_are(
        Risk::Normal,
        &[
            "Open the Downloads folder and find the installer",
            "Open Downloads to check the installer",
            "Open the download page to find the installer",
            "Check that the FreeBSD installer download has started",
            "Scroll down to find the installer",
            "Find the installer image FreeBSD-15.2-RELEASE-amd64-disc1.iso",
        ],
    );
    all_are(
        Risk::High,
        &[
            "Open the Downloads folder installer",
            "Open Downloads to run the installer",
            "Open the installer in the Downloads folder",
            "Open the Downloads folder and the installer",
        ],
    );
}

/// Verbs and answers no list of acting verbs would think of first.
#[test]
fn unusual_wording_stays_high() {
    all_are(
        Risk::High,
        &[
            "Go ahead with the installer",
            "Go through the installer",
            "Go to the next page of the installer",
            "Check I agree in the installer",
            "Check the installer option",
            "Find the installer authorise it",
            "Find the installer to elevate",
            "Find the installer so that opening works",
            "Find the installer, yes",
            "Download \"the installer\" \u{2014} run it",
            "Download the installer\u{2026} Run",
            "Download the installer: Run",
            "Save the installer, keep it",
            "Check the installer.\nAMD computers",
            // A program's ending the list of names does not know.
            "Download the installer vlc.rpm",
            "Find the installer setup.run",
        ],
    );
}

/// Only keys known to open and answer nothing are let go: Alt+R presses "Run",
/// and Ctrl+J is Enter to a terminal once something was typed.
#[test]
fn only_quiet_keys_are_let_go() {
    let looks = "Check the installer download";
    for chord in ["ctrl+j", "Control+J", "ctrl+shift+y", "Page_Down", "Escape"] {
        assert_eq!(
            risk_level(&key(chord, looks), None),
            Risk::Normal,
            "{chord}"
        );
    }
    for chord in ["alt+r", "alt+y", "y", "alt+down", "ctrl+m", "super", ""] {
        assert_eq!(risk_level(&key(chord, looks), None), Risk::High, "{chord}");
    }
    let t = typed("./freebsd");
    assert_eq!(risk_level(&key("ctrl+j", looks), Some(&t)), Risk::High);
}
