//! Problem reports never get in the way, in the running session (a
//! `MockTracker` and a `ScriptedHearing`, never the real GitHub API): the Stop
//! key ends a question; no offer while a turn runs or another question waits;
//! ordinary requests still run; nothing unprompted when reporting is not set
//! up or was refused; the cool-down and the daily cap; the question is shown
//! too, and asked on a card when it cannot be heard; a crash's own words.

mod common;

use cc_assistant::approve::{Heard, ScriptedHearing};
use cc_assistant::report::{PICTURE_DECLINED_LINE, SEND_BUTTON};
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::ConfirmPolicy;
use cc_core::report::Outbox;
use cc_core::session::Decision;
use cc_core::session::question::WONT_DO;
use cc_core::testing::MockTracker;
use cc_core::traits::SendFailure;
use cc_core::workers::is_background;
use common::approve::eventually;
use common::{CLICK, Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const OFFER: &str = "That's gone wrong a few times. Should I let Anthony know so it can be fixed?";

fn finished(e: &AgentEvent) -> bool {
    matches!(e, AgentEvent::Finished { worker: 0 })
}

/// Submit `text` and wait for its turn to end (it fails: no replies left).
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

async fn settle() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

/// The request reached the model as a turn of its own.
async fn started(s: &Running, text: &'static str) {
    s.agent(
        "the request starting",
        |e| matches!(e, AgentEvent::Started { worker: 0, prompt } if prompt.contains(text)),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stop_key_ends_the_offer_without_asking_again() {
    let hearing = Arc::new(ScriptedHearing::held([]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(reporting(&hearing, &tracker));
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    eventually("the offer listening", || hearing.listening() == 1).await;
    s.send(UiCommand::StopAll);
    eventually("it stops listening", || hearing.listening() == 0).await;
    settle().await;
    assert_eq!(hearing.said(), [OFFER], "asked once, nothing more said");
    hearing.release(Heard::Said("yes".into()));
    settle().await;
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stop_key_takes_the_report_card_down() {
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        report: true,
        tracker: Some(tracker.clone()),
        overlay: true,
        cards: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("report a problem".into()));
    let UiEvent::HandOff { id, .. } = s
        .until("the report card", |e| matches!(e, UiEvent::HandOff { .. }))
        .await
    else {
        unreachable!()
    };
    s.send(UiCommand::StopAll);
    s.until(
        "the card taken down",
        |e| matches!(e, UiEvent::DismissCard(d) if *d == id),
    )
    .await;
    s.send(UiCommand::Card {
        id,
        button: "send".into(),
    });
    settle().await;
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_asked_while_a_turn_runs_and_its_complaint_reaches_it() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        control: true,
        confirm: Some(ConfirmPolicy::Every),
        ..reporting(&hearing, &tracker)
    });
    fail(&s, "open my email").await;
    s.model.push(CLICK);
    s.send(UiCommand::Submit("click the button".into()));
    let UiEvent::Confirm { id, .. } = s
        .until("the step's approval", |e| {
            matches!(e, UiEvent::Confirm { .. })
        })
        .await
    else {
        unreachable!()
    };
    // Said to the running turn: it steers it, and nothing asks over its approval.
    s.send(UiCommand::Submit("that's not right".into()));
    settle().await;
    assert_eq!(hearing.says(), 0, "{:?}", hearing.said());
    s.send(UiCommand::Confirm {
        id,
        decision: Decision::Skip,
    });
    s.agent("the turn ending", finished).await;
    let last = s.model.requests.lock().unwrap().last().cloned().unwrap();
    assert!(last.user.contains("that's not right"), "{}", last.user);
    // Once it has ended, the trouble is offered.
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    assert_eq!(hearing.said()[0], OFFER);
    s.quit().await;
}

/// A background step that waits for approval.
const PAY: &str =
    r#"{"action":"click","x":0.5,"y":0.5,"message":"Pay £20 to Tesco","review":true}"#;

#[tokio::test(flavor = "multi_thread")]
async fn no_offer_while_a_background_step_waits_for_its_yes() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        replies: vec![PAY],
        control: true,
        back: true,
        ..reporting(&hearing, &tracker)
    });
    s.send(UiCommand::Submit("in the background, pay Tesco".into()));
    s.until(
        "the background review",
        |e| matches!(e, UiEvent::Review { worker, .. } if is_background(*worker)),
    )
    .await;
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    settle().await;
    assert_eq!(hearing.says(), 0, "{:?}", hearing.said());
    // His yes goes to the step it was meant for.
    let verb = cc_core::session::question::step_verb(&serde_json::from_str(PAY).unwrap(), None);
    s.send(UiCommand::Submit(format!("yes, {verb} it")));
    s.agent(
        "the background step ran",
        |e| matches!(e, AgentEvent::Executed { worker, .. } if is_background(*worker)),
    )
    .await;
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    // Its task then fails (no replies left): now the trouble is offered.
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_mentions_trouble_still_runs() {
    for (text, words) in [
        (
            "My printer isn't working, can you help me fix it?",
            "My printer",
        ),
        ("It didn't work, try again please", "try again"),
    ] {
        let hearing = Arc::new(ScriptedHearing::answers(["no"]));
        let tracker = Arc::new(MockTracker::new());
        let s = start(reporting(&hearing, &tracker));
        fail(&s, "open my email").await;
        s.send(UiCommand::Submit(text.into()));
        started(&s, words).await;
        s.agent("the turn ending", finished).await;
        // The request ran instead of being taken as a complaint. Its own turn
        // then fails too (no replies left), and that second failure may be
        // offered as soon as it ends, before this line runs: only the
        // complaint's question ("…that something isn't working?") would
        // have been asked over the request.
        assert!(
            !hearing
                .said()
                .iter()
                .any(|l| l.contains("something isn't working")),
            "not asked over the request: {text}: {:?}",
            hearing.said()
        );
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_while_an_offer_is_due_still_runs_and_the_crash_is_offered_after() {
    // The crash offer waits for the greeting; a request said meanwhile runs.
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        crashed: true,
        replies: vec![r#"{"action":"done","message":"Here is the news."}"#],
        ..reporting(&hearing, &tracker)
    });
    s.send(UiCommand::Submit("read me the news".into()));
    started(&s, "read me the news").await;
    s.agent("the turn ending", finished).await;
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    let first = &hearing.said()[0];
    assert_eq!(
        first,
        "I had a problem the last time I was running. Should I let Anthony know so it can be fixed?"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_the_tracker_refuses_the_token_he_is_not_asked_again() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes", "yes"]));
    let tracker = Arc::new(MockTracker::new().failing([SendFailure::NotSetUp; 8]));
    let s = start(reporting(&hearing, &tracker));
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    eventually("the not-set-up line", || {
        hearing.said().iter().any(|l| l.contains("aren't set up"))
    })
    .await;
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    settle().await;
    assert_eq!(hearing.listens(), 1, "{:?}", hearing.said());
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_the_daily_cap_a_direct_request_files_nothing() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(reporting(&hearing, &tracker));
    let outbox = Outbox::open(&s.dir.path().join("reports"));
    for _ in 0..3 {
        outbox.record_sent(jiff::Timestamp::now()).unwrap();
    }
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the line", || !hearing.said().is_empty()).await;
    assert!(
        hearing.said()[0].contains("already told Anthony"),
        "{:?}",
        hearing.said()
    );
    assert_eq!(hearing.listens(), 0);
    settle().await;
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_spoken_no_more_trouble_is_not_offered_for_a_while() {
    let hearing = Arc::new(ScriptedHearing::answers(["no", "yes", "yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(reporting(&hearing, &tracker));
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    eventually("the no", || hearing.said().iter().any(|l| l == WONT_DO)).await;
    // The exchange ends after its line: keeping the cool-down is its last
    // step. A request said before it ends is held back (the floor is asking).
    let outbox = Outbox::open(&s.dir.path().join("reports"));
    eventually("the cool-down kept", || {
        outbox.remembered().quiet_until.is_some()
    })
    .await;
    settle().await;
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    settle().await;
    assert_eq!(hearing.listens(), 1, "{:?}", hearing.said());
    assert!(tracker.calls().is_empty(), "{:?}", tracker.calls());
    // Kept for the next run.
    let kept = Outbox::open(&s.dir.path().join("reports")).remembered();
    assert!(kept.quiet_until.is_some(), "{kept:?}");
    // He can still ask himself.
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_no_before_a_restart_still_keeps_it_quiet() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        declined_before: true,
        ..reporting(&hearing, &tracker)
    });
    fail(&s, "open my email").await;
    fail(&s, "read me the news").await;
    settle().await;
    assert_eq!(hearing.says(), 0, "{:?}", hearing.said());
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_question_is_shown_and_a_card_asks_when_it_cannot_be_heard() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]).no_speaker());
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        overlay: true,
        cards: true,
        ..reporting(&hearing, &tracker)
    });
    s.send(UiCommand::Submit("report a problem".into()));
    s.until(
        "the question shown",
        |e| matches!(e, UiEvent::Notice(n) if n.contains("Should I let Anthony know")),
    )
    .await;
    let UiEvent::HandOff { id, buttons, .. } = s
        .until("the card instead", |e| matches!(e, UiEvent::HandOff { .. }))
        .await
    else {
        unreachable!()
    };
    assert!(buttons.iter().any(|b| b == SEND_BUTTON), "{buttons:?}");
    s.send(UiCommand::Card {
        id,
        button: "send".into(),
    });
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_to_the_picture_still_sends_the_note_and_says_so_plainly() {
    for answer in ["no", "no, don't send a picture", "no thanks, just the note"] {
        let hearing = Arc::new(ScriptedHearing::answers(["yes", answer]));
        let tracker = Arc::new(MockTracker::new());
        let s = start(Setup {
            files_repo: true,
            ..reporting(&hearing, &tracker)
        });
        s.send(UiCommand::Submit("report a problem".into()));
        eventually("the issue filed", || tracker.filed().len() == 1).await;
        eventually("the line after", || hearing.said().len() >= 4).await;
        let said = hearing.said();
        assert_eq!(said[2], PICTURE_DECLINED_LINE, "{answer}: {said:?}");
        assert!(!said.iter().any(|l| l == WONT_DO), "{answer}: {said:?}");
        assert_eq!(said[3], "Okay, I've told Anthony.", "{answer}");
        s.quit().await;
    }
}
