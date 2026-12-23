//! The downloads rule where a review found it too wide or too narrow
//! (2026-12-23).

use super::{
    Consent, DOWNLOAD_REASON, Danger, KEEP_REASON, Risk, SAVE_REASON, Step, danger, downloads,
    risk_level, risky_review_after, with_consent,
};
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

fn open(target: &str) -> Action {
    Action {
        action: ActionKind::Tool,
        name: Some("open".into()),
        args: Some(serde_json::json!({"target": target})),
        ..Action::default()
    }
}

fn save_chord(message: &str) -> Action {
    Action {
        action: ActionKind::Key,
        text: Some("ctrl+s".into()),
        message: Some(message.into()),
        ..Action::default()
    }
}

fn held_after(action: &Action, before: &[Action], consent: Consent) -> Option<String> {
    let steps: Vec<Step> = before
        .iter()
        .map(|action| Step {
            action,
            outcome: "ok",
        })
        .collect();
    with_consent(risky_review_after(action, &steps), action, &steps, consent)
}

fn held(action: &Action, consent: Consent) -> Option<String> {
    held_after(action, &[], consent)
}

/// The site chooses a file's name: only its last ending says what it is.
#[test]
fn a_flagged_file_is_ordinary_only_by_its_ending() {
    for m in [
        "Click Keep to keep photo-album.zip",
        "Click Keep to keep invoice.pdf.zip",
        "Keep my document.zip",
        "Keep picture.iso",
        "Keep the photo cat.jpg.7z",
    ] {
        for consent in [Consent::PROGRAM, Consent::FILE] {
            assert_eq!(
                held(&click(m), consent).as_deref(),
                Some(KEEP_REASON),
                "{m}"
            );
        }
    }
    for m in [
        "Keep report.pdf",
        "Keep the photo",
        "Click Keep to keep my-zip.pdf",
    ] {
        assert_eq!(held(&click(m), Consent::FILE), None, "{m}");
    }
}

/// Going to a page, or finding one, that only mentions a download.
#[test]
fn a_page_about_a_download_is_not_one() {
    for m in [
        "Click the search result for the FreeBSD download",
        "Click the first result for FreeBSD download",
        "Click the search button to find the FreeBSD download",
        "Press the button to search for the FreeBSD download",
        "Click the link to look for the download",
        "Open the ISO-IMAGES folder on download.freebsd.org",
        "Click the amd64 folder on https://download.freebsd.org/releases/",
        "Open the page for the FreeBSD download",
    ] {
        assert!(!downloads(&click(m), None), "{m}");
        assert_eq!(held(&click(m), Consent::NONE), None, "{m}");
    }
    for m in [
        "Click the button to download from download.freebsd.org",
        "Click the link on the results page for the download",
        "Click the FreeBSD download",
        "Click https://example.com/download",
        "Click the download button in the first result",
        "Close the search to download it",
    ] {
        assert!(downloads(&click(m), None), "{m}");
        assert!(held(&click(m), Consent::NONE).is_some(), "{m}");
    }
}

/// Ctrl+S on what is no file asks as little as a click there.
#[test]
fn the_save_chord_on_settings_saves_no_file() {
    assert_eq!(held(&save_chord("Save the settings"), Consent::NONE), None);
    for m in [
        "Press Ctrl+S",
        "Save the letter",
        "",
        "Open the settings",
        "Don't save",
    ] {
        let why = held(&save_chord(m), Consent::NONE);
        assert_eq!(why.as_deref(), Some(SAVE_REASON), "{m}");
        assert_eq!(held(&save_chord(m), Consent::FILE), None, "{m}");
    }
}

/// Asking for an ordinary file does not cover a program's.
#[test]
fn a_program_s_file_needs_a_request_for_a_program() {
    for a in [
        click("Click Download PhotoViewerSetup.exe"),
        click("Download setup.exe"),
        click("Save code.deb"),
        open("https://example.com/get/setup.exe"),
        open("https://example.com/get/tool.AppImage?x=1"),
    ] {
        assert_eq!(risk_level(&a, None), Risk::High, "{a:?}");
        assert_eq!(danger(&a, None), Some(Danger::Software), "{a:?}");
        for consent in [Consent::FILE, Consent::NONE] {
            let why = held(&a, consent).expect("asked");
            assert!(why.contains(Danger::Software.warning()), "{why}");
        }
        assert_eq!(held(&a, Consent::PROGRAM), None, "{a:?}");
    }
    let iso = open("https://example.com/x.iso");
    assert_eq!(risk_level(&iso, None), Risk::Normal);
    assert_eq!(held(&iso, Consent::FILE), None);
    assert_eq!(held(&iso, Consent::NONE).as_deref(), Some(DOWNLOAD_REASON));
}

/// SPEC 5.4: letting someone in is High however it is fetched.
#[test]
fn a_remote_access_tool_is_high_however_it_is_fetched() {
    let any = [Consent::PROGRAM, Consent::NONE];
    for a in [
        open("https://download.anydesk.com/AnyDesk.exe"),
        open("https://www.remoteutilities.com/download/host.zip"),
        click("Download the Zoho Assist installer"),
        click("Download TigerVNC"),
        click("Download VNC Connect"),
        click("Download Remote Utilities"),
        click("Download the remote program"),
    ] {
        assert_eq!(danger(&a, None), Some(Danger::RemoteAccess), "{a:?}");
        for consent in any {
            let why = held(&a, consent).expect("asked");
            assert!(why.contains(Danger::RemoteAccess.warning()), "{why}");
        }
    }
    // The name was only in an earlier step.
    for site in [
        "https://anydesk.com/en/downloads",
        "https://www.remoteutilities.com/download/",
    ] {
        for m in [
            "Click the Download button",
            "Download host.msi",
            "Click Save",
        ] {
            for consent in any {
                let why = held_after(&click(m), &[open(site)], consent).expect("asked");
                assert!(why.contains("someone else"), "{m}: {why}");
            }
        }
    }
    // Reading its page downloads nothing.
    let page = open("https://anydesk.com/en");
    assert_eq!(risk_level(&page, None), Risk::Normal);
    assert_eq!(held(&page, Consent::NONE), None);
}

/// A risky word that only names the file he asked for.
#[test]
fn a_word_in_the_file_s_name_does_not_hold_what_he_asked_for() {
    for m in [
        "Download the invoice for order 1234",
        "Download the blog post as a PDF",
        "Download the disk image in raw format",
        "Click Download for the order form",
    ] {
        assert!(held(&click(m), Consent::NONE).is_some(), "{m}");
        assert_eq!(held(&click(m), Consent::FILE), None, "{m}");
    }
    for m in [
        "Download the PDF and share it",
        "Download the PDF to share it",
        "Download the invoice, order it again",
        "Download the file then post",
        "Order the download",
        "Download the PDF. Submit the order",
        "Download the file and format the text",
        "Download it, will post it",
        "Download the draft and send",
        "Download the file, submit",
    ] {
        assert!(held(&click(m), Consent::PROGRAM).is_some(), "{m}");
    }
    let mut flagged = click("Download the invoice for order 1234");
    flagged.review = Some(true);
    assert!(held(&flagged, Consent::PROGRAM).is_some());
    let mut says = click("Download the invoice for order 1234");
    says.say = Some("I'll share it with Bob.".into());
    assert!(held(&says, Consent::PROGRAM).is_some());
}
