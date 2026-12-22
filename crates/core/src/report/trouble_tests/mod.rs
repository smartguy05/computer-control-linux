//! The trouble detector over a fake clock: thresholds, the window, Stop,
//! background work, the retry offer's order, complaints and repeats
//! (`quiet.rs`: when it must not ask, the cool-down and the daily cap).

mod quiet;
mod screen;

use super::trouble::*;
use crate::CoreError;
use jiff::Timestamp;
use std::time::Duration;

/// `mins` minutes after a fixed start.
pub(super) fn at(mins: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + mins * 60).unwrap()
}

pub(super) fn detector() -> Detector {
    Detector::new(Rules::new(3))
}

pub(super) fn failed(d: &mut Detector, request: &str, kind: Trouble, mins: i64) {
    d.observe(
        Signal::Turn {
            request: request.into(),
            ended: Ended::Failed(kind),
            foreground: true,
        },
        at(mins),
    );
}

pub(super) fn ended(d: &mut Detector, request: &str, how: Ended, mins: i64) {
    d.observe(
        Signal::Turn {
            request: request.into(),
            ended: how,
            foreground: true,
        },
        at(mins),
    );
}

pub(super) fn free() -> Moment {
    Moment::default()
}

#[test]
fn the_default_rules_are_the_documented_ones() {
    let r = Rules::new(3);
    assert_eq!(r.window, Duration::from_secs(10 * 60));
    assert_eq!((r.same_kind, r.any_kind), (2, 3));
    assert_eq!(r.repeats, 3);
    assert_eq!(r.repeat_window, Duration::from_secs(5 * 60));
    assert_eq!(r.not_caught, 3);
    assert_eq!(r.cool_down, Duration::from_secs(6 * 60 * 60));
    assert_eq!(r.max_per_day, 3);
    assert_eq!(Rules::new(1).max_per_day, 1);
}

#[test]
fn failure_kinds_come_from_the_error_text() {
    let kind = |e: CoreError| Trouble::of(&e.to_string());
    assert_eq!(kind(CoreError::StepLimit(20)), Some(Trouble::StepLimit));
    assert_eq!(kind(CoreError::Cancelled), None, "Stop is not a failure");
    assert_eq!(
        kind(CoreError::Model(
            "HTTP 500 Internal Server Error: oops".into()
        )),
        Some(Trouble::Model)
    );
    assert_eq!(
        kind(CoreError::Parse("no JSON".into())),
        Some(Trouble::Model)
    );
    assert_eq!(
        kind(CoreError::Model(
            "error sending request for url (https://api.example/v1): client error (Connect)".into()
        )),
        Some(Trouble::Offline)
    );
    assert_eq!(
        kind(CoreError::Hidden("Signal".into())),
        Some(Trouble::Refused)
    );
    assert_eq!(
        kind(CoreError::Desktop("no screen".into())),
        Some(Trouble::Other)
    );
}

#[test]
fn one_ordinary_failure_never_offers() {
    for kind in [
        Trouble::StepLimit,
        Trouble::Model,
        Trouble::Offline,
        Trouble::Refused,
        Trouble::Other,
    ] {
        let mut d = detector();
        failed(&mut d, "open my email", kind, 0);
        assert_eq!(d.offer(at(1), free()), None, "{kind:?}");
    }
}

#[test]
fn two_of_a_kind_or_three_of_any_kind_within_ten_minutes_offer() {
    let mut d = detector();
    failed(&mut d, "open my email", Trouble::Model, 0);
    failed(&mut d, "read my email", Trouble::Model, 4);
    let offer = d.offer(at(4), free()).expect("two of a kind");
    assert_eq!(offer.reason, Reason::SameFailure(Trouble::Model));
    assert_eq!(offer.evidence, ["open my email", "read my email"]);

    let mut d = detector();
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Other, 3);
    assert_eq!(d.offer(at(3), free()), None, "two different kinds");
    failed(&mut d, "c", Trouble::StepLimit, 6);
    let offer = d.offer(at(6), free()).expect("three of any kind");
    assert_eq!(offer.reason, Reason::Failures);
}

#[test]
fn failures_outside_the_window_do_not_add_up() {
    let mut d = detector();
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 11);
    assert_eq!(d.offer(at(11), free()), None);
    let mut d = detector();
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Other, 6);
    failed(&mut d, "c", Trouble::StepLimit, 12);
    assert_eq!(d.offer(at(12), free()), None, "the first is too old");
}

#[test]
fn a_stopped_turn_is_not_a_failure() {
    let mut d = detector();
    for m in 0..5 {
        ended(&mut d, "open my email", Ended::Cancelled, m);
    }
    assert_eq!(d.offer(at(5), free()), None);
    failed(&mut d, "a", Trouble::Model, 6);
    ended(&mut d, "b", Ended::Cancelled, 7);
    assert_eq!(d.offer(at(7), free()), None, "one failure and a Stop");
}

#[test]
fn background_failures_count_only_when_handed_off_as_failed() {
    let mut d = detector();
    for m in 0..4 {
        d.observe(
            Signal::Turn {
                request: "find flights".into(),
                ended: Ended::Failed(Trouble::Model),
                foreground: false,
            },
            at(m),
        );
    }
    assert_eq!(d.offer(at(4), free()), None, "background turns never count");
    d.observe(
        Signal::HandOffFailed {
            request: "find flights".into(),
        },
        at(5),
    );
    d.observe(
        Signal::HandOffFailed {
            request: "find hotels".into(),
        },
        at(6),
    );
    let offer = d.offer(at(6), free()).expect("two failed hand-offs");
    assert_eq!(offer.reason, Reason::SameFailure(Trouble::HandOff));
}

#[test]
fn the_retry_offer_goes_first() {
    let mut d = detector();
    failed(&mut d, "find rover.au", Trouble::StepLimit, 0);
    failed(&mut d, "find rover.au", Trouble::StepLimit, 2);
    let waiting = Moment {
        retry_open: true,
        ..free()
    };
    assert_eq!(d.offer(at(2), waiting), None, "never in the same breath");
    d.observe(Signal::Retry(RetryEnd::Declined), at(3));
    let offer = d
        .offer(at(3), free())
        .expect("after the retry was declined");
    assert_eq!(offer.reason, Reason::SameFailure(Trouble::StepLimit));
}

#[test]
fn a_declined_retry_after_one_failure_is_not_enough() {
    let mut d = detector();
    failed(&mut d, "find rover.au", Trouble::StepLimit, 0);
    d.observe(Signal::Retry(RetryEnd::Declined), at(1));
    assert_eq!(d.offer(at(1), free()), None);
}

#[test]
fn a_failed_retry_offers_and_a_good_one_clears_the_trouble() {
    let mut d = detector();
    failed(&mut d, "find rover.au", Trouble::StepLimit, 0);
    d.observe(Signal::Retry(RetryEnd::Failed), at(3));
    let offer = d
        .offer(at(3), free())
        .expect("the stronger model failed too");
    assert_eq!(offer.reason, Reason::RetryFailed);
    assert!(offer.evidence.contains(&"find rover.au".to_string()));

    let mut d = detector();
    failed(&mut d, "find rover.au", Trouble::StepLimit, 0);
    d.observe(Signal::Retry(RetryEnd::Succeeded), at(3));
    failed(&mut d, "open my email", Trouble::StepLimit, 4);
    assert_eq!(
        d.offer(at(4), free()),
        None,
        "the success cleared the first"
    );
}

#[test]
fn a_crash_on_the_last_run_offers_once() {
    let mut d = detector();
    d.observe(Signal::Crashed, at(0));
    let offer = d.offer(at(0), free()).expect("a crash");
    assert_eq!(offer.reason, Reason::Crash);
    assert_eq!(d.offer(at(1), free()), None, "offered once");
}

#[test]
fn a_complaint_counts_only_after_a_failure() {
    let mut d = detector();
    d.observe(Signal::Said("that didn't work".into()), at(0));
    assert_eq!(d.offer(at(0), free()), None, "nothing failed");
    failed(&mut d, "open my email", Trouble::Model, 1);
    d.observe(Signal::Said("That didn't work.".into()), at(2));
    let offer = d.offer(at(2), free()).expect("a complaint after a failure");
    assert_eq!(offer.reason, Reason::Complaint);

    let mut d = detector();
    failed(&mut d, "open my email", Trouble::Model, 0);
    d.observe(Signal::Said("it's broken".into()), at(30));
    assert_eq!(d.offer(at(30), free()), None, "the failure is long past");
    d.observe(Signal::Said("open my email".into()), at(31));
    assert_eq!(d.offer(at(31), free()), None, "not a complaint");
}

#[test]
fn the_same_request_again_and_again_is_trouble() {
    let mut d = detector();
    ended(&mut d, "open my email", Ended::Ok, 0);
    ended(&mut d, "Open my email.", Ended::Ok, 1);
    assert_eq!(d.offer(at(1), free()), None, "twice is fine");
    ended(&mut d, "open my email please", Ended::Ok, 2);
    let offer = d.offer(at(2), free()).expect("three times");
    assert_eq!(offer.reason, Reason::Repeated);

    let mut d = detector();
    ended(&mut d, "open my email", Ended::Ok, 0);
    ended(&mut d, "what's the weather", Ended::Ok, 1);
    ended(&mut d, "open my calendar", Ended::Ok, 2);
    assert_eq!(d.offer(at(2), free()), None, "different requests");

    let mut d = detector();
    ended(&mut d, "open my email", Ended::Ok, 0);
    ended(&mut d, "open my email", Ended::Ok, 4);
    ended(&mut d, "open my email", Ended::Ok, 8);
    assert_eq!(d.offer(at(8), free()), None, "spread over eight minutes");
}

#[test]
fn speech_not_understood_three_times_in_a_row_is_trouble() {
    let mut d = detector();
    d.observe(Signal::NotCaught, at(0));
    d.observe(Signal::NotCaught, at(1));
    ended(&mut d, "what time is it", Ended::Ok, 1);
    d.observe(Signal::NotCaught, at(2));
    assert_eq!(d.offer(at(2), free()), None, "not in a row");
    d.observe(Signal::NotCaught, at(3));
    d.observe(Signal::NotCaught, at(3));
    let offer = d.offer(at(3), free()).expect("three in a row");
    assert_eq!(offer.reason, Reason::NotUnderstood);
}
