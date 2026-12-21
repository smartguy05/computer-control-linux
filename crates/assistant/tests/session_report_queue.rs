//! Reports that wait in the outbox, in the running session (a `MockTracker`,
//! never the real GitHub API): only reports queued in the last day count
//! toward the daily cap; when only queued reports fill it he hears that they
//! are waiting, never that the helper was told; a report given up after a
//! week leaves a notice for the helper.

mod common;

use cc_assistant::UiCommand;
use cc_assistant::UiEvent;
use cc_assistant::approve::ScriptedHearing;
use cc_assistant::report::{GAVE_UP_NOTICE, no_room_line, waiting_line};
use cc_core::report::Outbox;
use cc_core::testing::MockTracker;
use cc_core::traits::SendFailure;
use common::approve::eventually;
use common::{Setup, start};
use jiff::SignedDuration;
use std::sync::Arc;

fn reporting(hearing: &Arc<ScriptedHearing>, tracker: &Arc<MockTracker>) -> Setup {
    Setup {
        report: true,
        hearing: Some(hearing.clone()),
        tracker: Some(tracker.clone()),
        ..Setup::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn with_only_queued_reports_at_the_cap_he_hears_they_are_waiting() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new().failing([SendFailure::Unreachable; 20]));
    let s = start(Setup {
        queued: vec![SignedDuration::from_mins(30); 3],
        ..reporting(&hearing, &tracker)
    });
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the answer", || hearing.says() >= 1).await;
    let said = hearing.said();
    assert_eq!(said[0], waiting_line("Anthony"), "{said:?}");
    assert!(
        !said.iter().any(|l| l.contains("told")),
        "nothing was delivered: {said:?}"
    );
    assert!(tracker.filed().is_empty());
    s.quit().await;
}

/// No room today with nothing sent and nothing waiting (`max_per_day = 0`):
/// he never hears that notes are waiting, or that the helper was told.
#[tokio::test(flavor = "multi_thread")]
async fn with_no_room_and_nothing_waiting_he_is_told_nothing_untrue() {
    for queued in [vec![], vec![SignedDuration::from_hours(30)]] {
        let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
        let tracker = Arc::new(MockTracker::new());
        let s = start(Setup {
            max_per_day: Some(0),
            queued: queued.clone(),
            ..reporting(&hearing, &tracker)
        });
        s.send(UiCommand::Submit("report a problem".into()));
        eventually("the answer", || hearing.says() >= 1).await;
        let said = hearing.said();
        assert_eq!(said[0], no_room_line("Anthony"), "{queued:?}: {said:?}");
        assert!(
            !said
                .iter()
                .any(|l| l.contains("told") || l.contains("waiting")),
            "{queued:?}: {said:?}"
        );
        assert!(tracker.filed().is_empty());
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn reports_queued_more_than_a_day_ago_leave_room_for_a_new_one() {
    let hearing = Arc::new(ScriptedHearing::answers(["yes"]));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        queued: vec![SignedDuration::from_hours(30); 3],
        ..reporting(&hearing, &tracker)
    });
    s.send(UiCommand::Submit("report a problem".into()));
    eventually("the issue filed", || tracker.filed().len() == 1).await;
    assert_eq!(
        hearing.said()[0],
        "Should I let Anthony know that something isn't working?"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_given_up_after_a_week_leaves_a_notice_for_the_helper() {
    let hearing = Arc::new(ScriptedHearing::answers(Vec::<&str>::new()));
    let tracker = Arc::new(MockTracker::new());
    let s = start(Setup {
        queued: vec![SignedDuration::from_hours(8 * 24)],
        ..reporting(&hearing, &tracker)
    });
    // The outbox is first flushed a few seconds after start.
    s.until(
        "the notice",
        |e| matches!(e, UiEvent::Notice(n) if n == GAVE_UP_NOTICE),
    )
    .await;
    assert!(tracker.filed().is_empty(), "a week old: not sent");
    assert!(
        Outbox::open(&s.dir.path().join("reports"))
            .pending()
            .is_empty()
    );
    assert_eq!(hearing.says(), 0, "nothing said aloud");
    s.quit().await;
}
