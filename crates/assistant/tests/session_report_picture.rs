//! A report's picture, in the running session (a `MockTracker`, a
//! `ScriptedHearing` and a `MockDesktop`, never the real GitHub API): a stop
//! at the picture question ends the whole report (nothing sent or queued, and
//! an offer counts as declined), and the picture blurs every app marked
//! sensitive, whatever the user allowed for now.

mod common;

use cc_assistant::UiCommand;
use cc_assistant::approve::{Heard, ScriptedHearing};
use cc_core::AgentEvent;
use cc_core::report::Outbox;
use cc_core::testing::{MockTracker, TrackerCall};
use common::approve::eventually;
use common::report::HIDDEN_ID;
use common::{Running, Setup, start};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PICTURE: &str = "Should I include a picture of the screen?";

fn reporting(hearing: &Arc<ScriptedHearing>, tracker: &Arc<MockTracker>) -> Setup {
    Setup {
        report: true,
        files_repo: true,
        hearing: Some(hearing.clone()),
        tracker: Some(tracker.clone()),
        ..Setup::default()
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

async fn fail(s: &Running, text: &str) {
    s.send(UiCommand::Submit(text.into()));
    s.agent("the turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
}

/// Nothing was sent, queued or said to be sent.
fn nothing_sent(s: &Running, tracker: &MockTracker, hearing: &ScriptedHearing, what: &str) {
    assert!(tracker.calls().is_empty(), "{what}: {:?}", tracker.calls());
    let outbox = Outbox::open(&s.dir.path().join("reports"));
    assert!(outbox.pending().is_empty(), "{what}: nothing queued");
    let said = hearing.said();
    assert!(!said.iter().any(|l| l.contains("told")), "{what}: {said:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spoken_stop_at_the_picture_question_sends_nothing() {
    for answer in [
        "stop",
        "Stop.",
        "no, stop, don't send anything",
        "stop it",
        // A no to sending at all, not just to the picture.
        "no, don't send anything",
        "don't send it",
        "no, don't tell him",
        "send nothing",
    ] {
        let hearing = Arc::new(ScriptedHearing::answers(["yes", answer]));
        let tracker = Arc::new(MockTracker::new());
        let s = start(reporting(&hearing, &tracker));
        s.send(UiCommand::Submit("report a problem".into()));
        eventually("the picture question", || hearing.listens() >= 2).await;
        settle().await;
        assert_eq!(hearing.said()[1], PICTURE);
        nothing_sent(&s, &tracker, &hearing, answer);
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stop_key_at_the_picture_question_sends_nothing() {
    let hearing = Arc::new(ScriptedHearing::held(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(reporting(&hearing, &tracker));
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the picture question listening", || {
        hearing.listens() == 2 && hearing.listening() == 1
    })
    .await;
    s.send(UiCommand::StopAll);
    eventually("it stops listening", || hearing.listening() == 0).await;
    hearing.release(Heard::Said("yes".into()));
    settle().await;
    nothing_sent(&s, &tracker, &hearing, "the Stop key");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_at_the_picture_question_after_an_offer_counts_as_a_no() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes", "stop"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(reporting(&hearing, &tracker));
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    eventually("the picture question", || hearing.listens() >= 2).await;
    settle().await;
    nothing_sent(&s, &tracker, &hearing, "after an offer");
    let kept = Outbox::open(&s.dir.path().join("reports")).remembered();
    assert!(
        kept.quiet_until.is_some(),
        "the cool-down after a no started: {kept:?}"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_picture_blurs_every_sensitive_app_even_one_allowed_for_now() {
    for allow in ["for a while", "until hidden again", "for a request"] {
        let hearing = Arc::new(ScriptedHearing::answers(["yes", "yes"]));
        let tracker = Arc::new(MockTracker::new());
        let s = start(Setup {
            hidden_app: true,
            ..reporting(&hearing, &tracker)
        });
        match allow {
            "for a while" => {
                s.privacy
                    .allow_for(HIDDEN_ID, Some(Duration::from_secs(600)), Instant::now())
            }
            "until hidden again" => s.privacy.allow_for(HIDDEN_ID, None, Instant::now()),
            _ => s.privacy.allow_request(0, HIDDEN_ID),
        }
        assert!(!s.privacy.is_hidden(HIDDEN_ID, Instant::now()), "{allow}");
        s.send(UiCommand::Submit("report a problem".into()));
        eventually("the issue filed", || tracker.filed().len() == 1).await;
        let shots = s.desktop.shots();
        assert_eq!(shots.len(), 1, "{allow}: one picture");
        assert_eq!(
            shots[0],
            vec![HIDDEN_ID.to_string()],
            "{allow}: the allowed app was blurred in it"
        );
        assert!(
            tracker
                .calls()
                .iter()
                .any(|c| matches!(c, TrackerCall::Attach(..))),
            "{allow}"
        );
        assert!(
            !s.privacy.is_hidden(HIDDEN_ID, Instant::now()),
            "{allow}: the allowance itself is kept"
        );
        s.quit().await;
    }
}
