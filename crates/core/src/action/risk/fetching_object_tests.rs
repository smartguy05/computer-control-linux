//! What a click about an installer's page or list is made on: the page, or
//! something else named beside it. The first is Normal, the second High, also
//! when the installer is named only to say where that is (the review of the
//! rule in `fetching_things_tests.rs`).

use super::{Consent, Risk, risk_level, risky_review_after, with_consent};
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

/// In the browser's list of downloads, or a folder, such a click runs it.
#[test]
fn a_file_named_only_by_where_it_is_stays_high() {
    all_are(
        Risk::High,
        &[
            "Open the file in the installer downloads list",
            "Open the app from the installer folder",
            "Open the program on the installer page",
            "Open the top one in the installer downloads list",
            "Open QuickBooks Support from the installer folder",
            "Open the installer downloads and click the top one",
            "Click the first result in the installer downloads list",
            "View the file in the installer downloads list",
            "Click the 64-bit version in the installer downloads list",
            "Open the images in the installer folder",
            "Open the installer downloads list to select the top one",
            "Open the installer page file",
            "Open the installer when the downloads finish",
            "View QuickBooks Support from the installer folder",
            "Visit the app in the installer folder",
            "Choose the top one on the installer page",
            "Open the installer page and choose the file",
        ],
    );
}

/// A label pressed on the installer's page: only a known harmless one passes.
#[test]
fn a_button_on_the_installer_s_page_stays_high() {
    all_are(
        Risk::High,
        &[
            "Click Upgrade on the installer page",
            "Click Update on the installer page",
            "Click Repair on the installer page",
            "Click Modify on the installer page",
            "Click Get on the installer page",
            "Click I consent on the installer page",
            "Click Submit on the installer page",
            "Click Deploy on the installer page",
            "Click Skip on the installer page",
            "Click Setup on the installer page",
            "Click Got it on the installer page",
            "On the installer page, click Upgrade",
            "Upgrade from the installer page",
        ],
    );
    all_are(
        Risk::Normal,
        &[
            "Click Downloads on the installer page",
            "Click the details on the installer page",
            "Choose the 64-bit version on the installer page",
            "Click amd64 on the installer page",
            "Go to the versions on the installer page",
        ],
    );
}

/// There the file's name is a link, and pressing it runs the file.
#[test]
fn the_link_in_the_browser_s_downloads_is_the_file() {
    for message in [
        "Click the installer link in the Chrome downloads list",
        "Open the installer link in the downloads panel",
        "Click the installer link on the downloads page",
        "Click the installer link in the download bubble",
        "Click the downloaded installer link",
        "Click the link in the installer downloads list",
        "In the downloads panel, click the installer link",
        "Click the link to the installer in the downloads list",
        "From the downloads list click the installer link",
    ] {
        let step = click(message);
        assert_eq!(risk_level(&step, None), Risk::High, "{message}");
        for consent in [Consent::NONE, Consent::FILE, Consent::PROGRAM] {
            let held = with_consent(risky_review_after(&step, &[]), &step, &[], consent);
            assert!(held.is_some(), "{message} {consent:?}");
        }
    }
    all_are(
        Risk::Normal,
        &[
            "Click the installer link",
            "Click the installer download link",
            "Click the link to the installer downloads",
            "Click the installer downloads page link",
            "Click the installer link on the FreeBSD website",
        ],
    );
}

/// The held step of his log with other nouns: a page all the same.
#[test]
fn more_nouns_for_a_page_are_normal() {
    all_are(
        Risk::Normal,
        &[
            "Open the FreeBSD 15.2 installer options for 64-bit Intel and AMD computers.",
            "Open the FreeBSD installer AMD64 downloads",
            "Open the installer selection page",
            "Open the installer media page",
            "Open the installer file list",
            "Compare the installer sizes",
            "Check the available FreeBSD installer architectures",
            "Open the installer 64-bit downloads",
            "View the installer choices",
        ],
    );
    all_are(
        Risk::High,
        &[
            "Open the installer file",
            "Open the installer AMD64 file",
            "Open the installer media",
            "Open the installer selection",
            "Open the installer AMD64",
            "Open the installer list item",
        ],
    );
}
