//! What no longer asks.

use super::*;
use crate::action::command::readonly_tables::LOOKS;

#[test]
fn a_command_that_only_looks_runs_in_a_new_terminal() {
    let asked: Vec<_> = LOOKS
        .iter()
        .filter_map(|l| Some((l, enter_after(&terminal(), l)?)))
        .collect();
    assert!(asked.is_empty(), "{asked:#?}");
}

#[test]
fn every_enter_key_counts_the_same() {
    for enter in ["return", "Return", "enter", "KP_Enter"] {
        let mut steps = terminal();
        steps.push((typed("ls"), "ok"));
        assert_eq!(review(&key(enter), &steps), None, "{enter}");
    }
}

/// The owner's task (2026-12-23): steps 13 to 17 were a terminal opened, then
/// two typed commands, each held for his answer.
#[test]
fn one_command_after_another_runs() {
    let mut steps = terminal();
    for line in ["cd ~/Downloads", "ls -lh", "sha256sum FreeBSD.iso"] {
        assert_eq!(enter_after(&steps, line), None, "{line}");
        steps.push((typed(line), "ok"));
        steps.push((key("return"), "ok"));
    }
}

#[test]
fn looking_and_scrolling_leave_the_line_empty() {
    let mut steps = terminal();
    steps.push((a(r#"{"action":"look","monitor":1}"#), "ok"));
    steps.push((
        a(r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":-200}"#),
        "ok",
    ));
    assert_eq!(enter_after(&steps, "ls"), None);
}

#[test]
fn a_folder_typed_into_the_file_manager_opens() {
    for folder in [
        "~/Downloads",
        "~/Downloads/",
        "/home/ann/Downloads",
        "/home/ann/Downloads/My Files",
        "~",
        "/tmp",
    ] {
        assert_eq!(enter_after(&files_location(), folder), None, "{folder}");
    }
}

#[test]
fn a_web_address_in_the_address_bar_opens() {
    for url in [
        "https://www.freebsd.org/where/",
        "http://www.freebsd.org",
        "https://download.freebsd.org/releases/amd64/14.2/?C=M&O=D",
    ] {
        assert_eq!(enter_after(&address_bar(), url), None, "{url}");
    }
    let mut again = address_bar();
    again.push((typed("https://www.freebsd.org/where/"), "ok"));
    again.push((key("return"), "ok"));
    again.push((key("ctrl+l"), "ok"));
    assert_eq!(enter_after(&again, "https://www.freebsd.org/"), None);
    let browser = [
        (open_app("Google Chrome"), "ok: Launched Google Chrome"),
        (key("ctrl+l"), "ok"),
    ];
    assert_eq!(enter_after(&browser, "https://www.freebsd.org/"), None);
}

/// A download he allowed ends at the same prompt; checking it is not asked.
#[test]
fn a_check_after_a_download_he_allowed_runs() {
    let mut steps = terminal();
    steps.push((typed("wget https://a.example/FreeBSD.iso"), "ok"));
    assert!(review(&key("return"), &steps).is_some());
    steps.push((key("return"), "ok"));
    assert_eq!(enter_after(&steps, "sha256sum FreeBSD.iso"), None);
}

/// Ctrl+L selects the whole location, so what was there before is replaced:
/// Files and the browser may have been open already (a terminal may not).
#[test]
fn files_or_a_browser_that_was_already_open_works_too() {
    let files = [
        (
            open_app("Files"),
            "ok: Switched to Files, which was already open",
        ),
        (key("ctrl+l"), "ok"),
    ];
    assert_eq!(enter_after(&files, "~/Downloads"), None);
    let browser = [
        (
            open_app("Google Chrome"),
            "ok: Switched to Google Chrome, which was already open",
        ),
        (key("ctrl+l"), "ok"),
    ];
    assert_eq!(enter_after(&browser, "https://www.freebsd.org/"), None);
    // Without Ctrl+L the keyboard may be anywhere in it.
    assert!(enter_after(&files[..1], "~/Downloads").is_some());
    assert!(enter_after(&browser[..1], "https://www.freebsd.org/").is_some());
}
