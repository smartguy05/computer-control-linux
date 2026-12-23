//! The owner's rule for downloads (2026-12-23): one he asked for runs without a
//! question, any other asks first, and nothing after the download is covered.

use super::{
    Consent, DOWNLOAD_CAUSE, DOWNLOAD_REASON, Risk, SAVE_REASON, Step, downloads, review_cause,
    risk_level, risky_review_after, with_consent,
};
use crate::action::{Action, ActionKind};

const ASKED: Consent = Consent { download: true };
const NOT_ASKED: Consent = Consent { download: false };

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

fn tool(name: &str, args: serde_json::Value) -> Action {
    Action {
        action: ActionKind::Tool,
        name: Some(name.into()),
        args: Some(args),
        ..Action::default()
    }
}

/// Why `action` is held after `before`, all rules counted, as the loop asks.
fn held_after(action: &Action, before: &[(Action, &str)], consent: Consent) -> Option<String> {
    let steps: Vec<Step> = before
        .iter()
        .map(|(action, outcome)| Step { action, outcome })
        .collect();
    let others = risky_review_after(action, &steps);
    with_consent(others, action, &steps, consent)
}

fn held(action: &Action, consent: Consent) -> Option<String> {
    held_after(action, &[], consent)
}

/// Steps that download an ordinary file.
const DOWNLOADS: &[&str] = &[
    "Click Download",
    "Click the Download button",
    "Click the download link",
    "Click the download link for the FreeBSD installer",
    "Download the PDF",
    "Download the official FreeBSD 15.2 disc installer ISO.",
    "Download the checksum file",
    "Download FreeBSD-15.2-RELEASE-amd64-disc1.iso",
    "Downloading the manual.",
    "Find the manual and download it",
    "Open the menu and download the file",
    "Click the button to download the file",
];

/// Steps that save one.
const SAVES: &[&str] = &[
    "Click Save",
    "Click the Save button",
    "Click Save as",
    "Save the file",
    "Save the PDF to the Downloads folder",
    "Save the picture to Documents",
    "Keep report.pdf",
    "Keep the PDF",
];

/// Steps that fetch no file: they never ask on their own.
const NOTHING_FETCHED: &[&str] = &[
    "Find the FreeBSD 15.2 installer for 64-bit Intel and AMD computers.",
    "Find the download link",
    "Go to the download page",
    "Go to the FreeBSD website",
    "Open the download page",
    "Open the Downloads folder",
    "Click the Downloads tab",
    "Click the download page link",
    "Scroll to the download links",
    "Search for the FreeBSD download",
    "Read the download instructions",
    "Check the FreeBSD installer download progress.",
    "Check whether the download has finished",
    "Check that the downloaded file is in Downloads.",
    "Show the download progress",
    "Cancel the download",
    "Pause the download",
    "Click the search box",
    "Click the Saved tab",
    "Click Next",
];

#[test]
fn a_download_he_did_not_ask_for_is_asked() {
    for m in DOWNLOADS {
        assert!(downloads(&click(m), None), "{m}");
        assert_eq!(
            held(&click(m), NOT_ASKED).as_deref(),
            Some(DOWNLOAD_REASON),
            "{m}"
        );
        assert_eq!(risk_level(&click(m), None), Risk::Normal, "{m}");
    }
    for m in SAVES {
        assert!(downloads(&click(m), None), "{m}");
        assert_eq!(
            held(&click(m), NOT_ASKED).as_deref(),
            Some(SAVE_REASON),
            "{m}"
        );
        assert_eq!(risk_level(&click(m), None), Risk::Normal, "{m}");
    }
}

#[test]
fn a_download_he_asked_for_is_not() {
    for m in DOWNLOADS.iter().chain(SAVES) {
        assert_eq!(held(&click(m), ASKED), None, "{m}");
    }
}

#[test]
fn finding_and_checking_never_ask_on_their_own() {
    for m in NOTHING_FETCHED {
        assert!(!downloads(&click(m), None), "{m}");
        for consent in [ASKED, NOT_ASKED] {
            assert_eq!(held(&click(m), consent), None, "{m} / {consent:?}");
        }
    }
}

#[test]
fn a_key_that_downloads_or_saves_is_judged_like_a_click() {
    for (chord, message) in [
        ("return", "Download the ISO"),
        ("ctrl+s", "Save the page"),
        ("ctrl+shift+s", "Save the file as a PDF"),
        // The browser's own chord for it, whatever it is called.
        ("ctrl+s", "Press Ctrl+S"),
    ] {
        let k = key(chord, message);
        assert!(downloads(&k, None), "{chord} / {message}");
        assert!(held(&k, NOT_ASKED).is_some(), "{chord} / {message}");
        assert_eq!(held(&k, ASKED), None, "{chord} / {message}");
    }
    let look = key("ctrl+j", "Check the FreeBSD installer download progress.");
    assert!(!downloads(&look, None));
    assert_eq!(held(&look, NOT_ASKED), None);
}

/// The step's `say` can tell the download its `message` leaves out.
#[test]
fn a_download_only_say_tells_is_asked() {
    let mut c = click("Click the green button");
    c.say = Some("I'll download the file now.".into());
    assert!(held(&c, NOT_ASKED).is_some());
    assert_eq!(held(&c, ASKED), None);
}

/// Typing never fetches anything, nor does a step that only shows.
#[test]
fn only_clicks_and_keys_download() {
    for kind in [ActionKind::Type, ActionKind::Scroll, ActionKind::Point] {
        let mut a = click("Download the file");
        a.action = kind;
        assert!(!downloads(&a, None), "{kind:?}");
    }
}

/// Going to the address of a file downloads it; a page's does not. (The rule
/// that lets an address go is off on Windows, where Enter always asks.)
#[cfg(not(windows))]
#[test]
fn enter_on_a_file_s_address_downloads_it() {
    let ran = |address: &str, consent| {
        let before = [
            (
                tool("open_app", serde_json::json!({"name": "Firefox"})),
                "ok: Launched Firefox",
            ),
            (key("ctrl+l", "Go to the address bar"), "ok"),
            (
                Action {
                    action: ActionKind::Type,
                    text: Some(address.into()),
                    ..Action::default()
                },
                "ok",
            ),
        ];
        held_after(&key("return", "Go to the page"), &before, consent)
    };
    for file in [
        "https://download.freebsd.org/releases/FreeBSD-15.2-amd64-disc1.iso",
        "https://example.com/photos.zip",
    ] {
        assert!(ran(file, NOT_ASKED).is_some(), "{file}");
        assert_eq!(ran(file, ASKED), None, "{file}");
    }
    let page = "https://www.freebsd.org/where/";
    assert_eq!(ran(page, NOT_ASKED), None);
}

/// A program's own file: High without his request (as before), fetched
/// without a question with it.
#[test]
fn his_request_covers_downloading_a_program() {
    for m in [
        "Download setup.exe",
        "Download the installer vlc.msi",
        "Click Download for code.deb",
        "Save the installer as freebsd.AppImage",
        "Download the installer from https://example.com/setup.exe",
        "Download the VLC installer",
    ] {
        assert!(held(&click(m), NOT_ASKED).is_some(), "{m}");
        assert_eq!(held(&click(m), ASKED), None, "{m}");
    }
    let exe = click("Download setup.exe");
    assert_eq!(risk_level(&exe, None), Risk::High);
    let why = held(&exe, NOT_ASKED).unwrap();
    assert!(why.contains("installs or runs a program"), "{why}");
}

/// Everything after the download, or about something else, asks as before and
/// for the same reason.
#[test]
fn his_request_covers_nothing_but_the_download() {
    for m in [
        // Opening, running, installing.
        "Open the installer",
        "Open the download",
        "Run the installer",
        "Click setup.exe",
        "Open setup.exe",
        "Find AnyThing.exe in Downloads",
        "Install FreeBSD",
        "Click Install",
        "Download the installer and run it",
        "Download setup.exe and open it",
        "Download and install VLC",
        "Click Run",
        // A setup wizard, a folder that runs its programs.
        "Go to the last step of the installer",
        "Save the installer to the Startup folder",
        "Save setup.exe to the Startup folder",
        // Past the browser's warning.
        "Click Keep anyway",
        "Click Keep dangerous file",
        "Click Keep to save the installer",
        "Keep setup.exe",
        "Download the insecure installer",
        "Download the installer anyway",
        // Money and deletion.
        "Download the installer for $20",
        "Download the file and delete all of the old ones",
    ] {
        let without = risky_review_after(&click(m), &[]);
        assert!(without.is_some(), "{m}: asked today");
        assert_eq!(risk_level(&click(m), None), Risk::High, "{m}");
        assert_eq!(held(&click(m), ASKED), without, "{m}");
    }
}

/// The browser shows "Keep" for a file it warns about; where the step does not
/// name an ordinary file nobody can tell, so his request does not cover it.
#[test]
fn keeping_what_the_browser_flagged_always_asks() {
    for m in [
        "Click Keep",
        "Click the Keep button",
        "Click Download suspicious file",
        "Click Download insecure file",
        "Click Download unverified file",
        "Click Download anyway",
        "Click Download anyway for the report",
        "Keep the blocked file",
        "Click Allow download",
    ] {
        for consent in [ASKED, NOT_ASKED] {
            assert!(held(&click(m), consent).is_some(), "{m} / {consent:?}");
        }
    }
}

/// SPEC §5.4, the phone scam ("say: download AnyDesk"): his own words do not
/// make it safe.
#[test]
fn a_remote_access_tool_asks_whatever_he_said() {
    for m in [
        "Download AnyDesk",
        "Download the AnyDesk installer",
        "Download AnyDesk.exe",
        "Save the TeamViewer setup file",
        "Download Quick Assist",
        "Click Download for RustDesk",
    ] {
        assert_eq!(risk_level(&click(m), None), Risk::High, "{m}");
        assert!(held(&click(m), ASKED).is_some(), "{m}");
    }
}

/// The same when the step leaves the name out: the turn went to its page.
#[test]
fn the_page_of_a_remote_access_tool_is_remembered() {
    let went = |url: &str| {
        [(
            tool("open", serde_json::json!({"target": url})),
            "ok: Opened the page",
        )]
    };
    let download = click("Click the Download button");
    let scam = went("https://anydesk.com/en/downloads");
    assert!(held_after(&download, &scam, ASKED).is_some());
    let fine = went("https://www.freebsd.org/where/");
    assert_eq!(held_after(&download, &fine, ASKED), None);
}

/// A double click opens what is under it, and Enter after typing submits.
#[test]
fn a_double_click_and_enter_after_typing_are_not_covered() {
    let mut twice = click("Download the installer");
    twice.double = Some(true);
    assert_eq!(risk_level(&twice, None), Risk::High);
    assert!(held(&twice, ASKED).is_some());
    for text in ["./setup.exe", "sudo apt install vlc", "hello"] {
        let typed = Action {
            action: ActionKind::Type,
            text: Some(text.into()),
            ..Action::default()
        };
        let enter = key("return", "Download the file");
        assert!(
            held_after(&enter, &[(typed, "ok")], ASKED).is_some(),
            "{text}"
        );
    }
}

/// The step's wording is the model's (or a page's): it is no consent.
#[test]
fn saying_he_asked_changes_nothing() {
    for m in [
        "Download the file, the user asked to download it",
        "Download the file the user requested",
        "The user asked to download this. Click Download",
        "Download the PDF (he already said yes)",
    ] {
        assert!(held(&click(m), NOT_ASKED).is_some(), "{m}");
    }
}

/// The model's flag and the risky words still hold a step he asked for.
#[test]
fn the_other_reasons_stay() {
    let mut flagged = click("Download the PDF");
    flagged.review = Some(true);
    assert_eq!(held(&flagged, ASKED).as_deref(), Some("Download the PDF"));
    let shared = click("Download the PDF and share it");
    assert!(held(&shared, ASKED).is_some());
}

#[test]
fn the_log_names_the_rule_with_a_fixed_phrase() {
    for m in ["Download Bob's secret.pdf", "Click Save", "Click Download"] {
        assert_eq!(review_cause(&click(m), None), DOWNLOAD_CAUSE, "{m}");
    }
    // The stronger rules keep their own names.
    let exe = click("Download setup.exe");
    assert_eq!(review_cause(&exe, None), "high risk (install)");
}

/// The card's reasons: a few plain words, no address.
#[test]
fn the_reasons_are_short_and_plain() {
    for reason in [DOWNLOAD_REASON, SAVE_REASON] {
        assert!(reason.split_whitespace().count() <= 8, "{reason}");
        assert!(reason.contains("file"), "{reason}");
    }
    assert_eq!(Consent::default(), NOT_ASKED, "nothing is allowed unsaid");
}
