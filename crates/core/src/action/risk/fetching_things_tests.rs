//! A program's file named only for what a page, a list, a link or a download is
//! about ("installer images"), under any harmless verb (the owner's report,
//! 2026-12-24). A click or key is High for what it does to the file, not for
//! the noun: the list of looking verbs met a new harmless wording every day.
//!
//! The honest limit: a click is judged by the model's own words alone.

use super::{Consent, Danger, Risk, Step, danger, risk_level, risky_review_after, with_consent};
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

fn all_are(want: Risk, messages: &[&str]) {
    let wrong: Vec<_> = messages
        .iter()
        .filter(|m| risk_level(&click(m), None) != want)
        .collect();
    assert!(wrong.is_empty(), "not {want:?}: {wrong:#?}");
}

const IMAGES: &str = "Check the latest FreeBSD 15.2 installer images.";
const DOWNLOADS: &str =
    "Open the FreeBSD 15.2 installer downloads for 64-bit Intel and AMD computers.";
const ISO: &str = "Download the standard FreeBSD 15.2 AMD64 installer ISO in Chrome.";
const PROGRESS: &str = "Show the FreeBSD ISO download progress in Chrome.";

#[test]
fn his_held_steps_are_normal() {
    all_are(Risk::Normal, &[IMAGES, DOWNLOADS, ISO, PROGRESS]);
}

/// His whole run, on his own "download the free BSD ISO".
#[test]
fn his_run_asks_nothing_from_page_to_progress() {
    let mut taken: Vec<Action> = Vec::new();
    for message in [IMAGES, DOWNLOADS, ISO, PROGRESS] {
        let step = click(message);
        let steps: Vec<Step> = taken
            .iter()
            .map(|action| Step {
                action,
                outcome: "ok",
            })
            .collect();
        let held = risky_review_after(&step, &steps);
        let held = with_consent(held, &step, &steps, Consent::FILE);
        assert_eq!(held, None, "{message}");
        taken.push(step);
    }
}

#[test]
fn a_place_about_an_installer_is_normal_whatever_harmless_verb_leads() {
    let verbs = [
        "Check",
        "Open",
        "View",
        "See",
        "Go to",
        "Find",
        "Look at",
        "Show",
        "Browse",
        "Scroll to",
        "Click",
        "Select",
        "Visit",
        "Read",
        "Compare",
        "Expand",
        "Return to",
    ];
    let places = [
        "the installer images",
        "the FreeBSD installer downloads",
        "the installer page",
        "the FreeBSD 15.2 installer releases",
        "the installer download page",
        "the installer download progress",
        "the list of installer images",
        "the section about the installer",
        "the page for the installer",
        "the setup file downloads page",
    ];
    let all: Vec<String> = verbs
        .iter()
        .flat_map(|v| places.iter().map(move |p| format!("{v} {p}")))
        .collect();
    all_are(
        Risk::Normal,
        &all.iter().map(String::as_str).collect::<Vec<_>>(),
    );
}

#[test]
fn more_harmless_wording_is_normal() {
    all_are(
        Risk::Normal,
        &[
            "Check the official FreeBSD installer releases.",
            "Open the installer's checksum",
            "View the installer checksums",
            "Select the link to the installer images",
            "Click the installer link",
            "Select the installer download link",
            "Choose the 64-bit version on the installer page",
            "Open the folder with the installer",
            "Open the installer images folder",
            "Open the amd64 section of the installer downloads",
            "Expand the list of installer versions",
            "Switch to the tab with the installer downloads",
            "Close the installer page",
            "Go back to the installer downloads",
            "Start the FreeBSD installer download",
            "Read the installer release notes",
            "View the installer images, then scroll to the amd64 section",
            "Open the installer downloads and find the ISO",
        ],
    );
}

/// What it does to the file itself, however many places are named around it.
#[test]
fn acting_on_the_file_is_high_beside_any_place() {
    all_are(
        Risk::High,
        &[
            "Open the FreeBSD 15.2 installer",
            "Open the installer for 64-bit Intel and AMD computers",
            "Open the installer from the downloads page",
            "Open the installer in the downloads list",
            "Click the installer in the list",
            "Click the installer on the downloads page",
            "Select the installer in the Downloads folder",
            "Open the installer image",
            "Open the downloaded installer image",
            "Open the downloaded file in the folder",
            "Open the setup file from the installer page",
            "Run the installer from the installer page",
            "Launch the installer image",
            "Execute the downloaded program",
            "Start the installer",
            "Start the downloaded app",
            "Set up FreeBSD from the installer images",
            "Double-click the installer images",
            "Open the installer page and run the installer",
            "View the installer images, then open the installer",
            "Open the installer downloads. Open the installer.",
            "Check the installer downloads and open the downloaded file",
            "Open the installer page to install FreeBSD",
            "Browse the installer images and launch it",
            "Open the installer downloads to run it",
        ],
    );
}

#[test]
fn a_flagged_download_and_a_wizard_are_high_beside_any_place() {
    all_are(
        Risk::High,
        &[
            "Keep the installer in the downloads list",
            "Click Keep on the installer download",
            "Keep the installer download anyway",
            "Allow the installer download",
            "View the suspicious installer download",
            "Click Next in the installer",
            "Click Next on the installer page",
            "Click Finish on the installer page",
            "Click Agree in the setup file window",
            "Accept the licence on the installer page",
            "Accept the installer's license terms",
            "Click I agree on the installer page",
            "Continue with the installer",
            "View the next page of the installer",
        ],
    );
}

/// Unchanged: other dangers, and a program file's own name.
#[test]
fn other_dangers_win_over_a_place() {
    all_are(
        Risk::High,
        &[
            "Open the AnyDesk installer downloads",
            "Open setup.exe on the installer page",
            "View vlc.msi in the installer downloads",
            "Buy the installer on the downloads page",
            "Open the installer downloads and permanently delete them",
            "Open the installer downloads and click Run anyway",
        ],
    );
}

/// These open what is under or selected, whatever the wording says.
#[test]
fn a_double_click_and_an_opening_key_are_high() {
    for message in [IMAGES, DOWNLOADS, "View the installer page"] {
        let mut c = click(message);
        c.double = Some(true);
        assert_eq!(danger(&c, None), Some(Danger::Software), "{message}");
        for chord in ["Return", "KP_Enter", "space", "ctrl+o"] {
            let k = key(chord, message);
            assert_eq!(risk_level(&k, None), Risk::High, "{chord} {message}");
        }
        let quiet = key("ctrl+j", message);
        assert_eq!(risk_level(&quiet, None), Risk::Normal, "{message}");
    }
}

/// `say` is judged like `message`: neither hides the other.
#[test]
fn say_is_judged_by_what_it_does_too() {
    let say = |message: &str, say: &str| {
        let mut c = click(message);
        c.say = Some(say.into());
        risk_level(&c, None)
    };
    for s in [
        "I'll open the installer downloads.",
        "Opening the FreeBSD installer page.",
        "Viewing the installer images.",
    ] {
        assert_eq!(say(DOWNLOADS, s), Risk::Normal, "{s}");
    }
    for s in [
        "I'll open the installer.",
        "Opening the installer.",
        "Running the installer from the page.",
    ] {
        assert_eq!(say(DOWNLOADS, s), Risk::High, "{s}");
    }
}

/// The file's own link says no "download" but may fetch a program: it is asked
/// about like any download his words did not ask for.
#[test]
fn the_files_own_link_is_a_download() {
    let held = |message: &str, consent| {
        let step = click(message);
        with_consent(risky_review_after(&step, &[]), &step, &[], consent)
    };
    for message in [
        "Click the installer link",
        "Open the link to the installer",
        "Click the link for the FreeBSD installer ISO",
        "Click the installer ISO link",
    ] {
        assert!(held(message, Consent::NONE).is_some(), "{message}");
        assert_eq!(held(message, Consent::FILE), None, "{message}");
    }
    for message in [
        "Select the link to the installer images",
        "Click the installer page link",
        "Find the link to the installer",
    ] {
        assert_eq!(held(message, Consent::NONE), None, "{message}");
    }
}

/// Another clause than the one about the place may still act.
#[test]
fn what_is_done_beside_a_place_counts() {
    all_are(
        Risk::High,
        &[
            "Open the installer downloads. Open the file",
            "Open the installer page, then open it",
            "Open the installer page. Click Yes",
            "Open the installer downloads file",
            "Click Open on the installer page",
            "Browse the installer images and authorise it",
            "Go to the final page of the installer",
            "Open the Startup folder with the installer",
        ],
    );
    all_are(
        Risk::Normal,
        &[
            "Open the installer page and wait for it to load",
            "Open the installer page in a new tab",
            "View the last installer releases",
            "Open the installer documentation",
            "Open the installer page to choose the version",
        ],
    );
}
