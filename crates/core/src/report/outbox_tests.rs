//! The outbox: private files, oldest first, retries, giving up, the daily count.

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
    o.done(&id, at(40)).unwrap();
    assert_eq!(o.today(at(50)), 3, "sent after queued: still one report");
    assert_eq!(o.today(at(24 * 60 + 5)), 2, "the first is a day old");
    assert_eq!(o.today(at(3 * 24 * 60)), 1, "only the one still queued");
}

#[test]
fn a_report_that_keeps_failing_is_dropped_after_max_tries() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    let id = o.push(&report("a"), None, at(0)).unwrap();
    for n in 1..MAX_TRIES {
        assert_eq!(o.failed(&id, SendFailure::Busy).unwrap(), Kept::Retry);
        assert_eq!(o.pending()[0].tries, n);
    }
    assert_eq!(
        o.failed(&id, SendFailure::Unreachable).unwrap(),
        Kept::GaveUp
    );
    assert!(o.pending().is_empty());
}

#[test]
fn a_refused_token_or_report_is_not_retried() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    let id = o.push(&report("a"), None, at(0)).unwrap();
    assert_eq!(
        o.failed(&id, SendFailure::NotSetUp).unwrap(),
        Kept::NotSetUp
    );
    assert!(o.pending().is_empty());
    let id = o.push(&report("b"), None, at(1)).unwrap();
    assert_eq!(o.failed(&id, SendFailure::Rejected).unwrap(), Kept::GaveUp);
    assert!(o.pending().is_empty());
}

#[tokio::test]
async fn flush_sends_oldest_first() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("first"), None, at(0)).unwrap();
    o.push(&report("second"), None, at(1)).unwrap();
    let t = MockTracker::new();
    let f = flush(&o, &t, at(10)).await;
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
    let f = flush(&o, &t, at(10)).await;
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
    let f = flush(&o, &t, at(10)).await;
    assert!(f.not_set_up);
    assert!(o.pending().is_empty(), "never retried");
}

#[tokio::test]
async fn flush_sends_a_queued_picture() {
    let dir = tempfile::tempdir().unwrap();
    let o = Outbox::open(dir.path());
    o.push(&report("first"), Some(&[9, 9]), at(0)).unwrap();
    let t = MockTracker::new();
    flush(&o, &t, at(10)).await;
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
