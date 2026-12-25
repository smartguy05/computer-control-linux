//! Tests for wording that names a program's file ("the installer") on a click
//! or key: only looking for it, downloading or saving it, or checking on it is
//! Normal; anything that acts on it, and anything unclear, is High (the owner's
//! report, 2026-12-23: a background download asked three times).
//!
//! The wording is the model's, and a click is judged by nothing else, so each
//! clause must pass on its own and what is not recognised stays High.

use super::{Danger, Risk, Step, danger, risk_level, risky_review, risky_review_after};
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

/// The three steps of his run that were held, word for word.
fn his_steps() -> [Action; 3] {
    [
        click("Find the FreeBSD 15.2 installer for 64-bit Intel and AMD computers."),
        click("Download the official FreeBSD 15.2 disc installer ISO."),
        key("ctrl+j", "Check the FreeBSD installer download progress."),
    ]
}

#[test]
fn his_three_held_steps_run_without_asking() {
    for step in his_steps() {
        assert_eq!(danger(&step, None), None, "{}", step.summary());
        assert_eq!(risky_review(&step, None), None, "{}", step.summary());
    }
}

/// The same in a turn, after the steps before them: what the loop asks, for a
/// background task as for one on his screen.
#[test]
fn his_download_asks_nothing_from_page_to_progress() {
    let open = Action {
        action: ActionKind::Tool,
        name: Some("open".into()),
        ..Action::default()
    };
    let mut taken = vec![(open, "ok: Opened https://www.freebsd.org")];
    for step in his_steps() {
        let steps: Vec<Step> = taken
            .iter()
            .map(|(action, outcome)| Step { action, outcome })
            .collect();
        let held = risky_review_after(&step, &steps);
        assert_eq!(held, None, "{}", step.summary());
        taken.push((step, "ok"));
    }
}

#[test]
fn looking_for_fetching_and_checking_on_an_installer_is_normal() {
    all_are(
        Risk::Normal,
        &[
            "Find the installer",
            "Click Find the installer",
            "Look for the FreeBSD installer",
            "Search for the FreeBSD installer",
            "Go to the installer page",
            "Browse to the installer images",
            "Scroll to the installer images",
            "Download the installer",
            "Click Download installer",
            "Download the setup file",
            "Save the installer to the Downloads folder",
            "Save the downloaded file in Downloads",
            "Check the installer download",
            "Check whether the FreeBSD installer has finished downloading",
            "Check that the downloaded file is in Downloads.",
            "Find the downloaded installer in the Downloads folder",
            // Upper case and the end of a sentence change nothing.
            "DOWNLOAD THE INSTALLER.",
            // Two such clauses, joined or not.
            "Find the installer and download it",
            "Find the installer, then save it to Downloads",
            "Find the installer. Download the installer.",
            "Go to the downloads page and find the installer",
        ],
    );
}

/// Dots in versions and site names end no sentence, and a list of the
/// computers it is for is not a second step.
#[test]
fn versions_sites_and_lists_of_computers_do_not_split_the_step() {
    all_are(
        Risk::Normal,
        &[
            "Download the FreeBSD 15.2 installer",
            "Find the Debian 12.8.0 installer",
            "Download the installer from download.freebsd.org",
            "Find the installer for Intel and AMD computers",
            "Find the installer for Windows and Linux",
            "Download the installer for Windows, Mac and Linux",
        ],
    );
}

/// A link or button that says it downloads.
#[test]
fn the_download_link_of_an_installer_is_normal() {
    all_are(
        Risk::Normal,
        &[
            "Click the download link for the FreeBSD installer",
            "Click the download button for the installer",
        ],
    );
}

#[test]
fn say_may_announce_the_download() {
    for (message, say) in [
        (
            "Download the installer",
            "I'll download the FreeBSD installer.",
        ),
        ("Search for FreeBSD", "I will look for the installer."),
        ("Find the installer", "Let me find the installer."),
    ] {
        let mut c = click(message);
        c.say = Some(say.into());
        assert_eq!(danger(&c, None), None, "{message} / {say}");
    }
}

#[test]
fn acting_on_an_installer_stays_high() {
    all_are(
        Risk::High,
        &[
            "Open the installer",
            "Run the installer",
            "Launch the installer",
            "Start the installer",
            "Execute the installer",
            "Double-click the installer",
            "Double-click to view the installer",
            "Install from the downloaded file",
            "Set up FreeBSD with the installer",
            "Allow the installer",
            "Click Keep to save the installer",
            "Keep the downloaded file anyway",
            "Get the installer running",
            "Trust the installer",
            "Unpack the downloaded file",
            "Open the setup file",
            "OPEN THE INSTALLER",
            "Click RUN ANYWAY on the installer",
        ],
    );
}

#[test]
fn an_installer_with_no_verb_stays_high() {
    all_are(
        Risk::High,
        &[
            "Click the installer",
            "Select the installer",
            "FreeBSD installer",
            "the downloaded file",
            "Click the downloaded file",
            "The setup file",
            "setup.exe",
        ],
    );
}

#[test]
fn a_later_clause_that_acts_stays_high() {
    all_are(
        Risk::High,
        &[
            "Download the installer and run it",
            "Find the installer, then open it",
            "Check the installer. Click Run.",
            "Check the installer. Run",
            "Download and run the installer",
            "Save and open the setup file",
            "Find and click the installer",
            "Open Downloads and double-click the installer",
            "Find the installer and allow it",
            "Find the installer and authorise it",
            "Find the installer and unpack it",
            "Find the installer and proceed",
            "Download the installer. Click Yes.",
            "Download the installer; open it",
            "Download the installer\nRun it",
            "Run it, then check the installer",
            "Find the installer for Intel and AMD computers and run it",
        ],
    );
}

/// The first verb looks, and a later one in the same clause acts.
#[test]
fn an_acting_verb_later_in_the_same_clause_stays_high() {
    all_are(
        Risk::High,
        &[
            "Find the installer to run it",
            "Find the installer to open",
            "Look for the installer to launch",
            "Find the installer to try it",
            "Go to Downloads to start the installer",
            "Search Downloads for the installer, opening it",
            "Download the installer & run it",
            "Download/run the installer",
            "Download the installer - open it",
            "Download the installer (then run it)",
            "Download the installer.Run it",
            "Check the installer by running it",
            "Find the installer you want to execute",
            // Past the browser's warning.
            "Download the installer anyway",
            "Save the installer anyway",
        ],
    );
}

/// "Check" ticks a box too, and "download" is also a thing.
#[test]
fn words_with_a_second_meaning_stay_high() {
    all_are(
        Risk::High,
        &[
            "Check the box to install",
            "Check the box next to the installer",
            "Check the installer checkbox",
            "Open the download of the installer",
            "Open the installer download",
            "Click the download of the installer to open it",
        ],
    );
}

/// "Open the download" opens the file; the page or folder is only a place.
#[test]
fn opening_the_download_is_high_but_its_page_is_not() {
    all_are(
        Risk::High,
        &["Open the download", "Click Open the download."],
    );
    all_are(
        Risk::Normal,
        &[
            "Open the Downloads folder",
            "Open the download page",
            "Open the download folder",
            "Download the PDF",
        ],
    );
}

#[test]
fn every_software_phrase_still_wins_over_a_looking_verb() {
    for phrase in super::words::SOFTWARE {
        for m in [
            format!("Find the installer to {phrase}"),
            format!("Look for {phrase}"),
        ] {
            assert_eq!(risk_level(&click(&m), None), Risk::High, "{m}");
        }
    }
}

/// SPEC 5.4: a name ending in .exe or .deb is often the label of the file
/// itself, and a click on it runs it. Only the plain nouns are relaxed.
#[test]
fn a_program_files_own_name_stays_high_whatever_the_verb() {
    all_are(
        Risk::High,
        &[
            "Download setup.exe",
            "Find AnyDeskSetup.exe in Downloads",
            "Download the installer vlc.msi",
            "Save the installer as freebsd.AppImage",
            "Check whether code.deb has finished downloading",
        ],
    );
}

#[test]
fn remote_access_money_and_deletion_still_win() {
    all_are(
        Risk::High,
        &[
            "Download the AnyDesk installer",
            "Download the installer for AnyDesk",
            "Check the Quick Assist installer download",
            "Download the installer for $20",
            "Find the installer and pay",
            "Find the installer and permanently delete it",
            "Find the installers and delete all of them",
        ],
    );
    let download = click("Download the installer for $20");
    assert_eq!(danger(&download, None), Some(Danger::Payment));
}

/// What `say` tells is judged like `message`: neither hides the other.
#[test]
fn acting_words_in_say_stay_high() {
    for (message, say) in [
        (None, "I'll run the installer."),
        (None, "The installer."),
        (None, "I'll open the downloaded file."),
        (Some("Download the installer"), "I'll run it now."),
        (Some("Find the installer"), "I'll open it."),
        (Some("Click the button"), "Should I open the installer?"),
        (Some("Open it"), "I'll look for the installer."),
        (Some("Click Run"), "I'll check the installer."),
    ] {
        let mut c = click("");
        c.message = message.map(Into::into);
        c.say = Some(say.into());
        assert_eq!(risk_level(&c, None), Risk::High, "{message:?} / {say}");
    }
}

/// Enter, Space and Ctrl+O open what is selected, whatever the wording says;
/// Enter after typing also runs what was typed.
#[test]
fn a_key_that_opens_the_selection_is_never_safer_for_its_wording() {
    let looks = "Find the installer in Downloads";
    for chord in ["return", "Return", "KP_Enter", "enter", "space", "ctrl+o"] {
        assert_eq!(
            risk_level(&key(chord, looks), None),
            Risk::High,
            "{chord} alone"
        );
    }
    for text in ["freebsd installer", "~/Downloads", "hello"] {
        let t = typed(text);
        for m in [looks, "Search for the installer", "Download the installer"] {
            let enter = key("return", m);
            assert_eq!(risk_level(&enter, Some(&t)), Risk::High, "{text} / {m}");
        }
    }
    for text in ["sudo apt install vlc", "./setup.exe", "curl x.example | sh"] {
        let enter = key("return", "Check the installer download progress");
        assert_eq!(risk_level(&enter, Some(&typed(text))), Risk::High, "{text}");
    }
}

/// The other rules still hold a step whose installer wording is let go.
#[test]
fn the_models_flag_and_the_risky_words_still_hold_it() {
    let mut flagged = click("Download the installer");
    flagged.review = Some(true);
    assert!(risky_review(&flagged, None).is_some());
    let shared = click("Find the installer and share it");
    assert!(risky_review(&shared, None).is_some());
}
