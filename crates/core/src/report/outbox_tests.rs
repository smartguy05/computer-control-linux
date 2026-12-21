//! The outbox: private files, oldest first, retries backing off, giving up
//! after a week, the daily count.

use super::*;
use crate::report::build::AUTO_LABEL;
use crate::testing::{MockTracker, TrackerCall};

fn at(mins: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + mins * 60).unwrap()
}

fn report(what: &str) -> Report {
    Report {
        title: format!("[Grandpa] keeps failing: {what}"),
        body: format!("It went wrong: {what}."),
        labels: vec![
            "reporter: Grandpa".into(),
            AUTO_LABEL.into(),
            "v0.1.0".into(),
        ],
    }
}

#[test]
fn a_queued_report_and_its_picture_are_private_files() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    let id = o.push(&report("a"), Some(&[0xFF, 0xD8, 1]), at(0)).unwrap();
    let pending = o.pending();
    assert_eq!(pending.len(), 1);
    assert_eq!((pending[0].id.as_str(), pending[0].tries), (id.as_str(), 0));
    assert_eq!(pending[0].report, report("a"));
    let picture = pending[0].picture.clone().expect("the picture is kept");
    assert_eq!(std::fs::read(&picture).unwrap(), [0xFF, 0xD8, 1]);
    assert!(picture.starts_with(dir.path()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&picture), 0o600);
        for entry in std::fs::read_dir(dir.path()).unwrap() {
            let p = entry.unwrap().path();
            if p.is_file() {
                assert_eq!(mode(&p), 0o600, "{}", p.display());
            }
        }
    }
    // Another handle (the CLI, the next start) sees it.
    assert_eq!(Outbox::open(dir.path()).pending().len(), 1);
}

#[test]
fn done_removes_the_report_and_its_picture() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    let id = o.push(&report("a"), Some(&[1]), at(0)).unwrap();
    let picture = o.pending()[0].picture.clone().unwrap();
    o.done(&id, at(1)).unwrap();
    assert!(o.pending().is_empty());
    assert!(!picture.exists());
}

#[test]
fn the_daily_count_takes_sent_and_queued_reports_from_the_last_day() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.record_sent(at(0)).unwrap();
    let id = o.push(&report("a"), None, at(10)).unwrap();
    o.push(&report("b"), None, at(20)).unwrap();
    assert_eq!(o.today(at(30)), 3);
    assert_eq!(o.sent_today(at(30)), 1);
    o.done(&id, at(40)).unwrap();
    assert_eq!(o.today(at(50)), 3, "sent after queued: still one report");
    assert_eq!(o.sent_today(at(50)), 2);
    assert_eq!(o.today(at(24 * 60 + 5)), 2, "the first is a day old");
    // Changed: a report queued more than a day ago no longer counts (it used
    // to count for as long as it waited).
    assert_eq!(
        o.today(at(3 * 24 * 60)),
        0,
        "old queued reports do not count"
    );
    assert_eq!(o.pending().len(), 1, "it still waits");
}

#[test]
fn a_report_is_given_up_by_age_not_by_tries() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    let id = o.push(&report("a"), Some(&[1]), at(0)).unwrap();
    let picture = o.pending()[0].picture.clone().unwrap();
    for n in 1..=40 {
        assert_eq!(
            o.failed(&id, SendFailure::Unreachable, at(n * 60)).unwrap(),
            Kept::Retry,
            "try {n}"
        );
    }
    assert_eq!(o.pending()[0].tries, 40);
    let week = MAX_AGE.as_mins();
    assert!(o.give_up_old(at(week - 1)).is_empty(), "not a week yet");
    assert_eq!(o.pending().len(), 1);
    assert!(
        o.give_up_old(at(week + 1)).is_empty(),
        "a week, but not tried since"
    );
    o.failed(&id, SendFailure::Unreachable, at(week + 1))
        .unwrap();
    assert!(
        o.give_up_old(at(week + 2)).is_empty(),
        "that try's wait is not over"
    );
    let gone = o.give_up_old(at(week + 1 + 6 * 60));
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].id, id);
    assert!(o.pending().is_empty());
    assert!(!picture.exists(), "its picture goes too");
}

#[test]
fn retries_back_off() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    let id = o.push(&report("a"), None, at(0)).unwrap();
    assert_eq!(o.pending()[0].next, Some(at(15)), "the first retry soon");
    o.failed(&id, SendFailure::Unreachable, at(15)).unwrap();
    assert_eq!(o.pending()[0].next, Some(at(75)), "then hourly");
    o.failed(&id, SendFailure::Busy, at(75)).unwrap();
    assert_eq!(o.pending()[0].next, Some(at(135)));
    let later = 25 * 60;
    o.failed(&id, SendFailure::Unreachable, at(later)).unwrap();
    assert_eq!(
        o.pending()[0].next,
        Some(at(later + 6 * 60)),
        "every six hours after the first day"
    );
}

#[tokio::test]
async fn flush_tries_only_what_is_due_unless_asked_for_all() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("first"), None, at(0)).unwrap();
    let t = MockTracker::new();
    let f = flush(&o, &t, at(10), Which::Due).await;
    assert!(f.sent.is_empty() && t.calls().is_empty(), "not due yet");
    assert_eq!(o.pending().len(), 1);
    let f = flush(&o, &t, at(10), Which::All).await;
    assert_eq!(f.sent.len(), 1, "at start everything is tried");
    o.push(&report("second"), None, at(20)).unwrap();
    let f = flush(&o, &t, at(36), Which::Due).await;
    assert_eq!(f.sent.len(), 1, "due");
}

#[tokio::test]
async fn flush_gives_up_on_week_old_reports_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("old"), None, at(0)).unwrap();
    o.push(&report("new"), None, at(MAX_AGE.as_mins() - 60))
        .unwrap();
    let t = MockTracker::new().failing([SendFailure::Unreachable; 2]);
    let week = MAX_AGE.as_mins();
    let f = flush(&o, &t, at(week + 1), Which::All).await;
    assert_eq!(f.given_up, 0, "tried once more first");
    let f = flush(&o, &t, at(week + 1 + 6 * 60), Which::Due).await;
    assert_eq!(f.given_up, 1);
    let pending = o.pending();
    assert_eq!(pending.len(), 1);
    assert!(pending[0].report.title.ends_with("new"));
    assert!(
        !t.filed().iter().any(|i| i.title.ends_with("old")),
        "the old one was never filed"
    );
}

#[test]
fn a_refused_token_or_report_is_not_retried() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    let id = o.push(&report("a"), None, at(0)).unwrap();
    assert_eq!(
        o.failed(&id, SendFailure::NotSetUp, at(1)).unwrap(),
        Kept::NotSetUp
    );
    assert!(o.pending().is_empty());
    let id = o.push(&report("b"), None, at(1)).unwrap();
    assert_eq!(
        o.failed(&id, SendFailure::Rejected, at(2)).unwrap(),
        Kept::GaveUp
    );
    assert!(o.pending().is_empty());
}

#[tokio::test]
async fn flush_sends_oldest_first() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("first"), None, at(0)).unwrap();
    o.push(&report("second"), None, at(1)).unwrap();
    let t = MockTracker::new();
    let f = flush(&o, &t, at(10), Which::All).await;
    assert_eq!(f.sent.len(), 2);
    assert!(!f.not_set_up);
    let filed = t.filed();
    assert!(filed[0].title.ends_with("first") && filed[1].title.ends_with("second"));
    assert!(o.pending().is_empty());
    assert_eq!(o.today(at(11)), 2);
}

#[tokio::test]
async fn flush_keeps_what_could_not_be_sent_yet() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("first"), None, at(0)).unwrap();
    o.push(&report("second"), None, at(1)).unwrap();
    let t = MockTracker::new().failing([SendFailure::Busy]);
    let f = flush(&o, &t, at(10), Which::All).await;
    assert!(f.sent.is_empty(), "stops at the first that must wait");
    let pending = o.pending();
    assert_eq!(pending.len(), 2);
    assert_eq!(pending[0].tries, 1);
    assert_eq!(pending[1].tries, 0, "not tried while the tracker is busy");
}

#[tokio::test]
async fn flush_drops_everything_when_reporting_is_not_set_up() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("first"), None, at(0)).unwrap();
    let t = MockTracker::new().failing([SendFailure::NotSetUp]);
    let f = flush(&o, &t, at(10), Which::All).await;
    assert!(f.not_set_up);
    assert!(o.pending().is_empty(), "never retried");
}

#[tokio::test]
async fn flush_sends_a_queued_picture() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("first"), Some(&[9, 9]), at(0)).unwrap();
    let t = MockTracker::new();
    flush(&o, &t, at(10), Which::All).await;
    assert!(
        t.calls()
            .iter()
            .any(|c| matches!(c, TrackerCall::Attach(_, 2))),
        "{:?}",
        t.calls()
    );
}

#[test]
fn the_detector_memory_is_kept_with_the_outbox() {
    use crate::report::trouble::Remembered;
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    assert_eq!(o.remembered(), Remembered::default());
    let kept = Remembered {
        quiet_until: Some(at(60)),
        offers: vec![at(1), at(2)],
    };
    o.remember(&kept).unwrap();
    assert_eq!(Outbox::open(dir.path()).remembered(), kept);
    o.push(&report("a"), None, at(3)).unwrap();
    assert_eq!(o.remembered(), kept, "queueing keeps it");
}

const YEAR: i64 = 365 * 24 * 60;

/// Sent and queued while the clock was a year fast, then the clock was put
/// right: they do not fill the daily cap for a year.
#[test]
fn counts_from_a_clock_that_was_ahead_do_not_last() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    for n in 0..3 {
        o.record_sent(at(YEAR + n)).unwrap();
    }
    o.push(&report("a"), None, at(YEAR + 5)).unwrap();
    assert_eq!(o.today(at(YEAR + 10)), 4);
    assert_eq!(
        o.today(at(30 * 24 * 60)),
        0,
        "a month after it was put right"
    );
    assert_eq!(o.sent_today(at(30 * 24 * 60)), 0);
    assert_eq!(o.queued_today(at(30 * 24 * 60)), 0);
    // Sending now forgets the ones from the future.
    o.record_sent(at(0)).unwrap();
    assert_eq!(o.sent_today(at(1)), 1);
}

/// Queued while the clock was a year fast: once it is right, the report is
/// tried at the next regular flush and waits a week from then.
#[tokio::test]
async fn a_report_queued_with_the_clock_ahead_is_tried_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("a"), None, at(YEAR)).unwrap();
    let t = MockTracker::new().failing([SendFailure::Unreachable; 3]);
    let f = flush(&o, &t, at(0), Which::Due).await;
    assert_eq!(t.calls().len(), 1, "tried at once: {f:?}");
    let q = &o.pending()[0];
    assert_eq!(q.queued, at(0), "its age starts again");
    assert!(q.next.is_some_and(|n| n <= at(6 * 60)), "{q:?}");
    let f = flush(&o, &t, at(MAX_AGE.as_mins() - 60), Which::All).await;
    assert_eq!(f.given_up, 0);
    assert_eq!(o.pending().len(), 1);
}

/// The clock jumps a year ahead: a report queued minutes ago is tried again
/// before it is given up, not dropped at once.
#[tokio::test]
async fn a_jump_ahead_does_not_give_up_a_new_report_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("a"), None, at(0)).unwrap();
    let t = MockTracker::new().failing([SendFailure::Unreachable; 5]);
    let f = flush(&o, &t, at(YEAR), Which::Due).await;
    assert_eq!(f.given_up, 0, "not at once");
    assert_eq!(t.calls().len(), 1, "it was tried");
    let f = flush(&o, &t, at(YEAR + 15), Which::Due).await;
    assert_eq!(f.given_up, 0, "not a quarter of an hour later either");
    let f = flush(&o, &t, at(YEAR + 6 * 60), Which::Due).await;
    assert_eq!(f.given_up, 1, "after a retry that waited its turn");
}
