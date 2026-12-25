//! Downloads by voice (the eyes-free profile: `confirm = "risky"`,
//! `approve_by = "voice"`): one he asked for is not asked again, any other is
//! asked aloud in one short question (the owner's rule, 2026-12-23).

mod common;

use cc_assistant::approve::ScriptedHearing;
use cc_core::config::{ApproveBy, ConfirmPolicy};
use cc_core::spoken::MAX_WORDS;
use common::approve::*;

const DOWNLOAD: &str = r#"{"action":"click","x":0.5,"y":0.5,"say":"Here is the manual.",
    "message":"Download https://files.example.com/manuals/washer.pdf"}"#;
const OPEN: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Open the installer"}"#;

/// What was said, and how many steps ran, with him answering `answer`.
async fn heard(request: &str, answer: &str, steps: &[&'static str]) -> (Vec<String>, usize) {
    let v = voiced(ApproveBy::Voice, ScriptedHearing::answers([answer]), 2);
    let (mut a, _, desktop) = agent(steps, v.confirmer.clone(), ConfirmPolicy::Risky);
    a.settings.listener = true;
    assert!(turn(&mut a, request).await.is_ok());
    (v.hearing.said(), clicks(&desktop))
}

#[tokio::test]
async fn a_download_he_asked_for_is_not_asked_again() {
    let request = "download the washing machine manual";
    let (said, ran) = heard(request, "no", &[DOWNLOAD, DONE]).await;
    assert_eq!(said, Vec::<String>::new());
    assert_eq!(ran, 1);
}

#[tokio::test]
async fn a_download_he_did_not_ask_for_is_asked_aloud() {
    let request = "find the washing machine manual";
    let (said, ran) = heard(request, "yes", &[DOWNLOAD, DONE]).await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(ran, 1, "a plain yes is enough");
    let q = &said[0];
    assert!(q.contains("download") && q.ends_with('?'), "{q}");
    assert!(!q.contains("://") && !q.contains('/'), "{q}");
    assert!(q.split_whitespace().count() <= MAX_WORDS, "{q}");
    let (_, ran) = heard(request, "no", &[DOWNLOAD, DONE]).await;
    assert_eq!(ran, 0);
}

#[tokio::test]
async fn opening_what_he_downloaded_is_still_asked() {
    let request = "download and install the program";
    let (said, ran) = heard(request, "yes", &[OPEN, DONE]).await;
    assert!(said[0].contains("installs or runs a program"), "{said:?}");
    assert_eq!(ran, 0, "a bare yes does not run a program");
}
