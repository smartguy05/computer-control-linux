//! What is asked aloud before a download he did not ask for: one short plain
//! question with the file or site when the step names it, never an address or a
//! path (the owner's rule, 2026-12-23).

use super::*;
use crate::action::about::{Place, about};
use crate::action::risk::{DOWNLOAD_REASON, SAVE_REASON};
use crate::spoken::MAX_WORDS;

fn click(message: &str) -> Action {
    Action {
        action: ActionKind::Click,
        x: Some(0.5),
        y: Some(0.5),
        message: Some(message.into()),
        ..Action::default()
    }
}

fn foreground(action: &Action) -> String {
    review_question(action, None, DOWNLOAD_REASON, Risk::Normal)
}

fn background(action: &Action, site: Option<&str>) -> String {
    let place = site.map(|s| Place::Site(s.into()));
    background_review_question(action, None, &about(action, None, place))
}

fn short_and_plain(q: &str) {
    assert!(q.ends_with('?'), "{q}");
    assert!(q.split_whitespace().count() <= MAX_WORDS, "too long: {q}");
    for odd in ["://", "/", "~", "www.", "%", "\\", "xn--"] {
        assert!(!q.contains(odd), "reads out {odd:?}: {q}");
    }
}

#[test]
fn it_asks_whether_to_download_by_name_when_it_has_one() {
    for (message, question) in [
        ("Click the Download button", "Should I download this file?"),
        ("Click Download", "Should I download this file?"),
        ("Download report.pdf", "Should I download report.pdf?"),
        (
            "Download the file from https://www.freebsd.org/where/x?y=1",
            "Should I download a file from freebsd.org?",
        ),
        (
            "Download https://files.example.com/a/b/report.pdf",
            "Should I download report.pdf from files.example.com?",
        ),
    ] {
        assert_eq!(foreground(&click(message)), question, "{message}");
    }
}

#[test]
fn it_asks_whether_to_save_for_a_save() {
    for (message, question) in [
        ("Click Save", "Should I save this file?"),
        (
            "Save report.pdf to the Downloads folder",
            "Should I save report.pdf?",
        ),
    ] {
        let q = review_question(&click(message), None, SAVE_REASON, Risk::Normal);
        assert_eq!(q, question, "{message}");
    }
}

/// Whatever the step says, on his screen and from a background task.
#[test]
fn it_is_short_and_reads_out_no_address_or_path() {
    for message in [
        "Download the official FreeBSD 15.2 disc installer ISO.",
        "Click the download link for the FreeBSD installer",
        "Download https://download.freebsd.org/releases/amd64/FreeBSD-15.2-amd64-disc1.iso",
        "Download the file from https://xn--pple-43d.com/file.pdf",
        "Download the report to ~/Downloads/2026/report.pdf",
        "Download the very long manual for the washing machine with every language in it and the \
         warranty and the list of all the spare parts you can get",
    ] {
        for q in [
            foreground(&click(message)),
            background(&click(message), None),
            background(&click(message), Some("example.com")),
        ] {
            short_and_plain(&q);
            let lower = q.to_lowercase();
            assert!(lower.contains("download"), "says what will happen: {q}");
        }
    }
}

/// The model, and the page it reads, must not choose the words he says yes to.
#[test]
fn the_step_s_own_say_is_not_the_question() {
    let mut c = click("Download report.pdf");
    c.say = Some("Should I show you the pictures?".into());
    assert_eq!(foreground(&c), "Should I download report.pdf?");
}

/// A button is still named as it is (`about_tests::a_background_step_says_where`);
/// an address in the step's words becomes its site.
#[test]
fn a_background_task_says_the_file_and_the_site() {
    for (message, question) in [
        (
            "Download report.pdf",
            "Your background task wants to download report.pdf. Shall I let it?",
        ),
        (
            "Download the file from https://www.freebsd.org/where/x?y=1",
            "Your background task wants to download a file from freebsd.org. Shall I let it?",
        ),
        (
            "Click the Download button",
            "Your background task wants to click the Download button. Shall I let it?",
        ),
    ] {
        assert_eq!(background(&click(message), None), question, "{message}");
    }
}

/// The browser's warning is said in the background too, where he sees nothing.
#[test]
fn a_background_task_says_that_the_browser_may_have_warned() {
    for m in ["Click Keep", "Click Download anyway", "Keep archive.zip"] {
        let q = background(&click(m), Some("example.com"));
        assert!(q.starts_with(KEEP_REASON), "{m}: {q}");
        assert!(q.contains("keep") && q.ends_with('?'), "{m}: {q}");
    }
    assert_eq!(
        background(&click("Click Keep"), None),
        "The browser may have warned about this file. Your background task wants to keep it. \
         Shall I let it?"
    );
    let q = background(&click("Click Keep anyway"), None);
    assert!(
        q.starts_with(KEEP_REASON) && q.contains("installs or runs"),
        "{q}"
    );
}

/// `open` on a file's link names the file and its site, never the link; one
/// the browser may have warned about says so.
#[test]
fn a_link_and_a_warned_file_have_their_own_question() {
    let open: Action = serde_json::from_str(
        r#"{"action":"tool","name":"open","args":{"target":"https://a.example.org/x/photos.zip?k=1"}}"#,
    )
    .unwrap();
    assert_eq!(
        foreground(&open),
        "Should I download photos.zip from a.example.org?"
    );
    let q = background(&open, Some("other.org"));
    assert!(q.contains("download photos.zip from a.example.org"), "{q}");
    assert!(!q.contains("other.org"), "{q}");
    short_and_plain(&q);
    let q = review_question(&click("Click Keep"), None, KEEP_REASON, Risk::Normal);
    assert_eq!(
        q,
        "The browser may have warned about this file. Should I keep this file?"
    );
}
