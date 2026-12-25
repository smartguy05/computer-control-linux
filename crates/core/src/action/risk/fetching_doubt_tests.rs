//! More of `fetching_tests.rs`: wording that starts with a looking or fetching
//! verb and still acts (the browser's own labels for a flagged download, a
//! setup wizard's pages and boxes, a folder that runs what is in it), and the
//! close variants of his steps that must not ask.

use super::{Danger, Risk, danger, risk_level};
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

fn all_are(want: Risk, messages: &[&str]) {
    let wrong: Vec<_> = messages
        .iter()
        .filter(|m| risk_level(&click(m), None) != want)
        .collect();
    assert!(wrong.is_empty(), "not {want:?}: {wrong:#?}");
}

/// Chrome's, Edge's and Firefox's words for keeping a download they flagged.
#[test]
fn keeping_a_flagged_download_stays_high() {
    all_are(
        Risk::High,
        &[
            "Click Download suspicious file for the installer",
            "Click Download insecure file for the installer",
            "Click Download unverified file for the installer",
            "Click Download dangerous file for the installer",
            "Download the insecure installer",
            "Download the blocked installer",
            "Download the uncommon installer",
            "Download the installer that isn't commonly downloaded",
            "Download the harmful installer",
            "Download the installer with a virus",
            "Download the installer despite the risk",
            "Download the installer regardless",
            "Download the installer even though it is unsigned",
            "Save the installer despite the browser's security alert",
            "Save the malware installer",
            "Get past the block to download the installer",
            "Click Allow download for the installer",
        ],
    );
}

#[test]
fn moving_a_setup_wizard_on_stays_high() {
    all_are(
        Risk::High,
        &[
            "Go to the last step of the installer",
            "Go to the final page of the installer",
            "Go to the last installer page",
            "Go to Finish in the installer",
            "Go to the following screen of the installer",
            "Go to the summary page of the installer",
            "Go to the end of the installer",
            "Go to the installer",
            "Go back to the first page of the installer",
            "Browse to the last step of the installer",
            "Scroll to the final page of the installer",
        ],
    );
    all_are(
        Risk::Normal,
        &[
            "Go to the FreeBSD download page for the installer",
            "Go to the FreeBSD website to find the installer",
            "Go to freebsd.org to find the installer",
            "Go to the Downloads folder to find the installer",
            "Go back to Downloads to find the installer",
            "Go to the search results for the installer",
        ],
    );
}

/// A program in the Startup folder runs at the next sign-in, with no click.
#[test]
fn saving_anywhere_but_the_usual_folders_stays_high() {
    all_are(
        Risk::High,
        &[
            "Save the installer to the Startup folder",
            "Save the installer in the Startup folder",
            "Save the installer to the autostart folder",
            "Save the installer to autorun",
            "Save the installer into the Programs folder",
            "Download the installer to the system folder",
            "Find the installer to download to the system folder",
        ],
    );
    all_are(
        Risk::Normal,
        &[
            "Save the installer to Documents",
            "Save the installer to your Downloads folder",
            "Save the installer to the desktop",
            "Save the installer into the Downloads folder",
            "Find the link to the installer",
        ],
    );
}

#[test]
fn a_download_named_without_the_is_still_the_file() {
    all_are(
        Risk::High,
        &[
            "Click download notification for the installer",
            "Click Download of the installer",
            "Select download entry for the installer",
            "Click download item for the installer",
            "Click download bubble for the installer",
            "Click Download complete for the installer",
            "Click download file for the installer",
        ],
    );
    all_are(
        Risk::Normal,
        &[
            "Click Download for the installer",
            "Click Download installer",
        ],
    );
}

#[test]
fn ticking_a_box_of_the_installer_stays_high() {
    all_are(
        Risk::High,
        &[
            "Check the license agreement in the installer",
            "Check the licence terms in the installer",
            "Check the desktop shortcut in the installer",
            "Check all components in the installer",
            "Check download updates in the installer",
            "Check that I have read the terms of the installer",
            "Check the installer",
        ],
    );
}

/// An address is one word: what follows the file's name in it hides nothing.
#[test]
fn a_program_file_inside_an_address_stays_high() {
    all_are(
        Risk::High,
        &[
            "Download the installer from https://example.com/setup.exe",
            "Download the installer from https://example.com/setup.exe?dl=1",
            "Download the installer from https://example.com/setup.exe#top",
            "Download the installer from https://example.com/setup.msi/download",
            "Download the installer from https://example.com/get?f=setup.exe&x=1",
            "Download the installer from https://example.com/vlc.rpm",
        ],
    );
    all_are(
        Risk::Normal,
        &["Download the installer from https://download.freebsd.org/releases/"],
    );
}

/// The action itself says it opens what is under it, whatever its wording.
#[test]
fn a_double_click_is_never_safer_for_its_wording() {
    for message in [
        "Find the FreeBSD installer in Downloads",
        "Download the installer",
        "Check that the downloaded file is in Downloads",
    ] {
        let mut c = click(message);
        assert_eq!(danger(&c, None), None, "{message}");
        c.double = Some(true);
        assert_eq!(danger(&c, None), Some(Danger::Software), "{message}");
    }
}

/// The prompt asks for `say` in this form ("Checking tomorrow's weather.").
#[test]
fn say_may_tell_the_download_as_it_happens() {
    let say = |message: &str, say: &str| {
        let mut c = click(message);
        c.say = Some(say.into());
        risk_level(&c, None)
    };
    for s in [
        "Downloading the FreeBSD installer.",
        "I'm downloading the FreeBSD installer.",
        "I am looking for the installer.",
        "Checking the installer download.",
        "Searching for the installer.",
        "Finding the installer.",
        "Saving the installer to Downloads.",
        "Browsing to the installer images.",
    ] {
        assert_eq!(say("Download the installer", s), Risk::Normal, "{s}");
    }
    for s in [
        "Downloading and running the installer.",
        "I'm running the installer.",
        "Opening the installer.",
        "Checking the license agreement in the installer.",
        "Downloading the suspicious installer.",
    ] {
        assert_eq!(say("Download the installer", s), Risk::High, "{s}");
    }
}

#[test]
fn close_variants_of_his_steps_are_normal() {
    all_are(
        Risk::Normal,
        &[
            "Show the FreeBSD installer download progress.",
            "See the installer download progress",
            "Download the FreeBSD 15.2 installer (about 1.2 GB).",
            "Download the FreeBSD installer and its checksum.",
            "Check that the installer finished downloading and is in Downloads.",
            "Check whether the installer is still downloading",
            // Showing it runs nothing: these were High only for their verb.
            "Show the installer",
            "See the installer",
        ],
    );
    all_are(
        Risk::High,
        &["Download the installer (about 1.2 GB) and run it"],
    );
}
