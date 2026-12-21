//! Consent to send a report over a scripted voice (no audio): only a clear
//! yes sends; the questions and lines; whether a reporter is built at all; the
//! dry-run preview.

use super::*;
use crate::approve::{Floor, Heard, Rules, ScriptedHearing};
use cc_core::action::risk::Risk;
use cc_core::config::{Config, DEFAULT_HELPER};
use cc_core::report::{Reason, Trouble};
use cc_core::session::question::{NOT_CAUGHT, WONT_DO};
use std::time::Duration;

fn rules() -> Rules {
    Rules {
        window: Duration::from_millis(15_000),
        retries: 2,
        wake: None,
    }
}

async fn answered(h: &ScriptedHearing) -> bool {
    agree(
        h,
        &offer_question("Anthony", Reason::Failures),
        &rules(),
        &Floor::new(),
    )
    .await
}

#[tokio::test]
async fn a_clear_yes_agrees() {
    for yes in ["yes", "Yes.", "yes, send it", "yes please"] {
        let h = ScriptedHearing::answers([yes]);
        assert!(answered(&h).await, "{yes:?}");
        assert_eq!(h.listens(), 1, "{yes:?}");
    }
}

#[tokio::test]
async fn anything_else_sends_nothing() {
    for answer in [
        "no",
        "No thanks.",
        "don't",
        "stop",
        "cancel",
        "skip it",
        "yes? no wait",
        "yes, no, wait",
        "[BLANK_AUDIO]",
        "Thank you.",
        "you",
        "",
    ] {
        let h = ScriptedHearing::answers([answer]);
        assert!(!answered(&h).await, "{answer:?} is not a yes");
    }
}

#[tokio::test]
async fn silence_a_timeout_or_a_broken_microphone_is_no() {
    let h = ScriptedHearing::heard([Heard::Nothing]);
    assert!(!answered(&h).await);
    let h = ScriptedHearing::heard([Heard::Failed("no microphone".into())]);
    assert!(!answered(&h).await);
    let h = ScriptedHearing::answers(["yes"]).no_speaker();
    assert!(!answered(&h).await, "a question nobody heard");
    assert_eq!(
        h.listens(),
        0,
        "nothing listened for after an unheard question"
    );
}

#[tokio::test]
async fn an_unclear_answer_is_asked_again_then_dropped() {
    let h = ScriptedHearing::answers(["the blue one", "banana", "seven o clock"]);
    assert!(!answered(&h).await);
    let said = h.said();
    assert!(said.iter().any(|l| l.starts_with(NOT_CAUGHT)), "{said:?}");
    assert_eq!(h.listens(), 3, "the retries, then no");
    let h = ScriptedHearing::answers(["the blue one", "yes"]);
    assert!(answered(&h).await, "a yes on the retry still counts");
}

#[tokio::test]
async fn a_no_ends_with_a_kind_line() {
    let h = ScriptedHearing::answers(["no"]);
    assert!(!answered(&h).await);
    let last = h.said().last().cloned().unwrap();
    assert!(last.starts_with("Okay, I won't"), "{last}");
    assert_eq!(last, WONT_DO);
}

#[tokio::test]
async fn the_floor_is_open_only_while_listening() {
    let floor = Floor::new();
    let h = ScriptedHearing::answers(["yes"]).watching(floor.clone());
    assert!(
        agree(
            &h,
            &offer_question("Anthony", Reason::Failures),
            &rules(),
            &floor
        )
        .await
    );
    assert_eq!(h.floor_seen(), [true]);
    assert!(!floor.is_open());
}

const REASONS: [Reason; 9] = [
    Reason::Failures,
    Reason::SameFailure(Trouble::StepLimit),
    Reason::SameFailure(Trouble::Model),
    Reason::RetryFailed,
    Reason::Crash,
    Reason::Complaint,
    Reason::NotUnderstood,
    Reason::Repeated,
    Reason::Asked,
];

#[test]
fn the_offer_is_short_kind_and_names_the_helper() {
    for reason in REASONS {
        let q = offer_question("Anthony", reason);
        assert!(q.text.contains("Anthony"), "{}", q.text);
        assert!(q.text.ends_with('?'), "{}", q.text);
        assert!(q.text.split_whitespace().count() <= 20, "{}", q.text);
        let lower = q.text.to_lowercase();
        for blame in [
            "your fault",
            "you did",
            "you made",
            "mistake",
            "wrong with you",
            "again and again",
            " he ",
            " she ",
        ] {
            assert!(!lower.contains(blame), "{}", q.text);
        }
        assert_eq!(q.risk, Risk::Normal);
        assert_eq!(q.explicit, None, "no high-risk re-ask");
        assert!(!q.explain.trim().is_empty());
    }
    assert_eq!(
        offer_question("Anthony", Reason::Failures).text,
        "That's gone wrong a few times. Should I let Anthony know so it can be fixed?"
    );
    assert!(
        offer_question(DEFAULT_HELPER, Reason::Failures)
            .text
            .contains("your helper")
    );
}

#[test]
fn the_offer_says_why_in_words_that_fit() {
    let text = |r| offer_question("Anthony", r).text;
    assert!(
        text(Reason::Crash).contains("last time"),
        "{}",
        text(Reason::Crash)
    );
    for r in [
        Reason::Crash,
        Reason::Complaint,
        Reason::Repeated,
        Reason::NotUnderstood,
        Reason::Asked,
    ] {
        assert!(!text(r).contains("a few times"), "{r:?}: {}", text(r));
    }
    // Asking the same thing again is no failure of his.
    assert!(
        !text(Reason::Repeated).contains("wrong"),
        "{}",
        text(Reason::Repeated)
    );
}

#[test]
fn the_explanation_says_what_goes_in_and_promises_nothing_false() {
    let q = offer_question("Anthony", Reason::Failures);
    let lower = q.explain.to_lowercase();
    assert!(!lower.contains("nothing private"), "{}", q.explain);
    assert!(lower.contains("what you asked me"), "{}", q.explain);
    assert!(
        lower.contains("nothing is sent if you say no"),
        "{}",
        q.explain
    );
}

#[test]
fn the_picture_is_its_own_question() {
    let q = picture_question();
    assert_eq!(q.text, "Should I include a picture of the screen?");
    assert_eq!(q.risk, Risk::Normal);
    assert_eq!(q.explicit, None);
    assert!(q.explain.to_lowercase().contains("hidden"), "{}", q.explain);
}

#[tokio::test]
async fn no_to_the_picture_is_not_a_no_to_the_report() {
    let h = ScriptedHearing::answers(["no"]);
    let spoken = crate::approve::converse_with(
        &h,
        &picture_question(),
        &rules(),
        &Floor::new(),
        PICTURE_DECLINED_LINE,
    )
    .await;
    assert_eq!(
        spoken,
        crate::approve::Spoken::Answered(cc_core::session::Decision::Skip)
    );
    assert_eq!(
        h.said().last().map(String::as_str),
        Some(PICTURE_DECLINED_LINE)
    );
    assert!(!h.said().iter().any(|l| l == WONT_DO), "{:?}", h.said());
}

#[test]
fn the_lines_after_sending() {
    assert_eq!(sent_line("Anthony"), "Okay, I've told Anthony.");
    assert_eq!(sent_line(DEFAULT_HELPER), "Okay, I've told your helper.");
    assert_eq!(
        QUEUED_LINE,
        "I couldn't reach the internet, so I'll send it later."
    );
    assert!(SEND_BUTTON.starts_with("send=") && SKIP_BUTTON.starts_with("skip="));
}

#[test]
fn the_default_config_builds_no_reporter() {
    assert!(!wanted(&Config::default()));
    let mut cfg = Config::default();
    cfg.report.enabled = true;
    assert!(wanted(&cfg));
}

#[test]
fn a_setup_that_cannot_send_is_explained_for_the_helper() {
    let mut cfg = Config::default();
    assert_eq!(setup_problem(&cfg, false), None, "off: nothing to say");
    cfg.report.enabled = true;
    let no_repo = setup_problem(&cfg, true).expect("no repo");
    assert!(no_repo.contains("repo"), "{no_repo}");
    cfg.report.repo = "helper/reports".into();
    let no_token = setup_problem(&cfg, false).expect("no token");
    assert!(no_token.contains("key set github"), "{no_token}");
    assert_eq!(setup_problem(&cfg, true), None, "ready");
}

#[test]
fn the_dry_run_shows_the_report_without_secrets() {
    let mut cfg = Config::default();
    cfg.report.reporter = "Grandpa".into();
    cfg.report.repo = "helper/reports".into();
    let about = About {
        version: "9.8.7".into(),
        log: None,
    };
    let key = "sk-ant-api03-Zx9Qw8Er7Ty6Ui5Op4As3Df2Gh1Jk0Lz";
    let text = preview(
        &cfg,
        &about,
        &format!("the email did not open, my key is {key}, card 4111 1111 1111 1111"),
    );
    assert!(text.contains("[Grandpa]"), "{text}");
    assert!(text.contains("reporter: Grandpa"), "{text}");
    assert!(
        text.contains("auto-report") && text.contains("v9.8.7"),
        "{text}"
    );
    assert!(text.contains("the email did not open"), "{text}");
    assert!(!text.contains(key), "{text}");
    assert!(!text.contains("4111 1111 1111 1111"), "{text}");
}
