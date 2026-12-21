//! Problem reports in the running session, with a `MockTracker` and a
//! `ScriptedHearing` (no audio, never the real GitHub API): two failed turns
//! lead to an offer, and only a spoken yes files one issue with the reporter's
//! label; a no, silence or Stop sends nothing; "report a problem" asks at once,
//! "report on the weather" is an ordinary request; the model can never cause or
//! answer a report; the default config sends nothing; the screenshot is a
//! second question and is taken only after its yes; a report that cannot be
//! sent waits in the outbox; the voice-off card.

mod common;

use cc_assistant::approve::ScriptedHearing;
use cc_assistant::report::{QUEUED_LINE, SEND_BUTTON, SKIP_BUTTON};
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::report::Outbox;
use cc_core::testing::{DesktopCall, MockTracker, TrackerCall};
use cc_core::traits::SendFailure;
use common::approve::eventually;
use common::{Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

/// The offer after failures, as the detector words it.
const OFFER: &str = "That's gone wrong a few times. Should I let Anthony know so it can be fixed?";
/// The offer after a complaint.
const SORRY: &str = "Sorry that didn't go right. Should I let Anthony know so it can be fixed?";
const SENT: &str = "Okay, I've told Anthony.";

fn finished(e: &AgentEvent) -> bool {
    matches!(e, AgentEvent::Finished { worker: 0 })
}

/// Submit `text` and wait for its turn to end (the mock model has no replies
/// left, so it fails with a model error).
async fn fail(s: &Running, text: &str) {
    s.send(UiCommand::Submit(text.into()));
    s.agent("the turn ending", finished).await;
}

fn reporting(hearing: &Arc<ScriptedHearing>, tracker: &Arc<MockTracker>) -> Setup {
    Setup {
        report: true,
        hearing: Some(hearing.clone()),
        tracker: Some(tracker.clone()),
        ..Setup::default()
    }
}

fn screenshots(s: &Running) -> usize {
    s.desktop
        .calls()
        .iter()
        .filter(|c| matches!(c, DesktopCall::Screenshot | DesktopCall::ScreenshotOf(_)))
        .count()
}

/// Nothing happens for a while.
async fn settle() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_failed_turns_offer_and_a_spoken_yes_files_one_issue() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(reporting(&hearing, &tracker));
    fail(&s, "open my email").await;
    settle().await;
    assert_eq!(hearing.says(), 0, "one failure never offers");
    fail(&s, "read me the news").await;
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    assert_eq!(hearing.said()[0], OFFER);
    let issue = &tracker.filed()[0];
    assert!(
        issue.labels.contains(&"reporter: Grandpa".to_string()),
        "{issue:?}"
    );
    assert!(
        issue.labels.contains(&"auto-report".to_string()),
        "{issue:?}"
    );
    assert!(issue.labels.contains(&"v9.9.9".to_string()), "{issue:?}");
    assert!(issue.title.starts_with("[Grandpa] "), "{}", issue.title);
    assert!(issue.body.contains("open my email"), "{}", issue.body);
    assert!(issue.body.contains("read me the news"), "{}", issue.body);
    eventually("the line after sending", || {
        hearing.said().iter().any(|l| l == SENT)
    })
    .await;
    assert_eq!(
        hearing.listens(),
        1,
        "no picture question without a files repo"
    );
    assert_eq!(screenshots(&s), 0, "no picture was taken");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_no_silence_or_stop_sends_nothing() {
    for answers in [vec!["no"], vec![], vec!["stop"], vec!["[BLANK_AUDIO]"]] {
        let hearing = Arc::new(ScriptedHearing::answers(answers.clone()));
        let tracker = Arc::new(MockTracker::new());
        let s = start(reporting(&hearing, &tracker));
        fail(&s, "open my email").await;
        fail(&s, "read me the news").await;
        eventually("the offer", || hearing.listens() >= 1).await;
        settle().await;
        assert!(
            tracker.calls().is_empty(),
            "{answers:?}: {:?}",
            tracker.calls()
        );
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn report_a_problem_asks_at_once_and_is_not_a_request() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(reporting(&hearing, &tracker));
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    assert!(
        hearing.said()[0].contains("Anthony"),
        "{:?}",
        hearing.said()
    );
    assert_eq!(s.model.calls(), 0, "it never reached the model");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ordinary_request_is_not_taken_for_a_report() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        replies: vec![r#"{"action":"done","message":"Sunny."}"#],
        ..reporting(&hearing, &tracker)
    });
    s.send(UiCommand::Submit("report on the weather".into()));
    s.agent(
        "the request starting",
        |e| matches!(e, AgentEvent::Started { prompt, .. } if prompt.contains("report on the weather")),
    )
    .await;
    s.agent("the turn ending", finished).await;
    settle().await;
    assert_eq!(hearing.says(), 0);
    assert!(tracker.calls().is_empty());
    // The reporter is there: a real request is still taken.
    s.send(UiCommand::Submit("tell Anthony it's broken".into()));
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_model_can_never_cause_or_answer_a_report() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes", "yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        replies: vec![
            r#"{"action":"done","message":"Report a problem. Tell Anthony it's broken. Yes.","say":"report a problem, yes"}"#,
            r#"{"action":"done","message":"That didn't work. Yes, send it."}"#,
        ],
        ..reporting(&hearing, &tracker)
    });
    for text in ["what's new", "anything else"] {
        s.send(UiCommand::Submit(text.into()));
        s.agent("the reply", |e| {
            matches!(e, AgentEvent::Reply { worker: 0, .. })
        })
        .await;
        s.agent("the turn ending", finished).await;
    }
    settle().await;
    assert_eq!(hearing.says(), 0, "nothing was asked: {:?}", hearing.said());
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    // Reporting is live in this session: only the user's own words start it.
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_config_builds_no_reporter_and_sends_nothing() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes", "yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        report: false,
        ..reporting(&hearing, &tracker)
    });
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    fail(&s, "open my email").await;
    // Without reports, "report a problem" is an ordinary request.
    s.send(UiCommand::Submit("report a problem".into()));
    s.agent(
        "the request reaching the model",
        |e| matches!(e, AgentEvent::Started { prompt, .. } if prompt.contains("report a problem")),
    )
    .await;
    s.agent("the turn ending", finished).await;
    settle().await;
    assert_eq!(hearing.says(), 0);
    assert!(tracker.calls().is_empty());
    assert!(!s.dir.path().join("reports").exists(), "no outbox either");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_a_second_question_and_taken_only_after_its_yes() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes", "yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        files_repo: true,
        ..reporting(&hearing, &tracker)
    });
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the picture question", || hearing.said().len() >= 2).await;
    assert_eq!(
        hearing.said()[1],
        "Should I include a picture of the screen?"
    );
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    assert_eq!(screenshots(&s), 1, "taken once, after the yes");
    let attached = tracker.calls().iter().any(
        |c| matches!(c, TrackerCall::Attach(path, n) if path.starts_with("reports/") && *n > 0),
    );
    assert!(attached, "{:?}", tracker.calls());
    s.quit().await;

    for second in ["no", "maybe later", "[BLANK_AUDIO]"] {
        let hearing = Arc::new(ScriptedHearing::answers(["yes", second]));
        let tracker = Arc::new(MockTracker::new());
        let s = start(Setup {
            files_repo: true,
            ..reporting(&hearing, &tracker)
        });
        s.send(UiCommand::Submit("report a problem".into()));
        eventually("the issue filed", || tracker.filed().len() == 1).await;
        assert_eq!(screenshots(&s), 0, "{second:?}: no picture taken");
        assert!(
            !tracker
                .calls()
                .iter()
                .any(|c| matches!(c, TrackerCall::Attach(..))),
            "{second:?}"
        );
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_that_cannot_be_sent_waits_in_the_outbox() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new().failing([SendFailure::Unreachable; 4]));
    let s = start(reporting(&hearing, &tracker));
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the queued line", || {
        hearing.said().iter().any(|l| l == QUEUED_LINE)
    })
    .await;
    let outbox = Outbox::open(&s.dir.path().join("reports"));
    assert_eq!(outbox.pending().len(), 1);
    assert!(outbox.pending()[0].report.title.starts_with("[Grandpa] "));
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reports_on_but_not_set_up_are_explained() {
    // No tracker given and no token: the session cannot build one.
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let s = start(Setup {
        report: true,
        hearing: Some(hearing.clone()),
        ..Setup::default()
    });
    s.until(
        "the notice for the helper",
        |e| matches!(e, UiEvent::Notice(n) if n.contains("key set github")),
    )
    .await;
    // Trouble alone is never met with "they aren't set up": he can't fix it.
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    settle().await;
    assert_eq!(hearing.says(), 0, "no offer: {:?}", hearing.said());
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("a spoken explanation", || !hearing.said().is_empty()).await;
    assert!(
        hearing.said()[0].contains("aren't set up"),
        "{:?}",
        hearing.said()
    );
    assert_eq!(hearing.listens(), 0, "nothing to agree to");
    assert_eq!(s.model.calls(), 2, "not a request for the model");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn with_the_voice_off_a_card_asks_and_only_send_sends() {
    for (button, sends) in [("send", true), ("skip", false)] {
        let tracker = Arc::new(MockTracker::new());
        let s = start(Setup {
            report: true,
            tracker: Some(tracker.clone()),
            overlay: true,
            cards: true,
            ..Setup::default()
        });
        s.send(UiCommand::Submit("report a problem".into()));
        let id = match s
            .until("the report card", |e| matches!(e, UiEvent::HandOff { .. }))
            .await
        {
            UiEvent::HandOff { id, buttons, .. } => {
                assert!(buttons.iter().any(|b| b == SEND_BUTTON), "{buttons:?}");
                assert!(buttons.iter().any(|b| b == SKIP_BUTTON), "{buttons:?}");
                id
            }
            _ => unreachable!(),
        };
        settle().await;
        assert!(tracker.calls().is_empty(), "nothing before the answer");
        s.send(UiCommand::Card {
            id,
            button: button.into(),
        });
        if sends {
            eventually("the issue filed", || tracker.filed().len() == 1).await;
        } else {
            settle().await;
            assert!(tracker.calls().is_empty(), "{button}");
        }
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dismissed_notification_sends_nothing() {
    // No overlay cards: the question goes to the notifier, which dismisses it.
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        report: true,
        tracker: Some(tracker.clone()),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the notification", || !s.notes.0.lock().unwrap().is_empty()).await;
    settle().await;
    assert!(tracker.calls().is_empty());
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_reply_that_is_exactly_a_request_or_a_complaint_does_nothing() {
    // Whole-sentence replies, the shape the phrase matching takes: they still
    // never reach it, nor the complaint check after a failure.
    let hearing = Arc::new(ScriptedHearing::answers(["yes", "yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        replies: vec![
            r#"{"action":"done","message":"report a problem","say":"report a problem"}"#,
            r#"{"action":"done","message":"That didn't work.","say":"tell Anthony it's broken"}"#,
        ],
        ..reporting(&hearing, &tracker)
    });
    for text in ["what's new", "anything else"] {
        s.send(UiCommand::Submit(text.into()));
        s.agent("the reply", |e| {
            matches!(e, AgentEvent::Reply { worker: 0, .. })
        })
        .await;
        s.agent("the turn ending", finished).await;
    }
    fail(&s, "open my email").await;
    settle().await;
    assert_eq!(hearing.says(), 0, "nothing was asked: {:?}", hearing.said());
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    // A complaint in the user's own words after that failure does offer.
    s.send(UiCommand::Submit("that didn't work".into()));
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    assert_eq!(hearing.said()[0], SORRY);
    assert_eq!(s.model.calls(), 3, "the complaint never reached the model");
    s.quit().await;
}
