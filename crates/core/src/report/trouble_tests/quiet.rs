//! When the detector must not ask: a question or reminder going on, the same
//! trouble again, the cool-down after a no, the daily cap, and after a report.

use super::*;

#[test]
fn never_while_a_question_or_a_reminder_is_going_on() {
    for busy in [
        Moment {
            asking: true,
            ..free()
        },
        Moment {
            reminder: true,
            ..free()
        },
        Moment {
            retry_open: true,
            ..free()
        },
    ] {
        let mut d = detector();
        failed(&mut d, "a", Trouble::Model, 0);
        failed(&mut d, "b", Trouble::Model, 1);
        assert_eq!(d.offer(at(1), busy), None, "{busy:?}");
        assert!(d.offer(at(2), free()).is_some(), "kept for later: {busy:?}");
    }
}

#[test]
fn an_offer_is_not_repeated_for_the_same_trouble() {
    let mut d = detector();
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 1);
    assert!(d.offer(at(1), free()).is_some());
    assert_eq!(d.offer(at(1), free()), None, "already offered");
    failed(&mut d, "c", Trouble::Other, 2);
    assert_eq!(d.offer(at(2), free()), None, "one new failure");
}

#[test]
fn after_a_no_it_stays_quiet_for_the_cool_down() {
    let mut d = detector();
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 1);
    assert!(d.offer(at(1), free()).is_some());
    d.declined(at(1));
    failed(&mut d, "c", Trouble::Model, 60);
    failed(&mut d, "d", Trouble::Model, 61);
    assert_eq!(d.offer(at(61), free()), None, "an hour later");
    failed(&mut d, "e", Trouble::Model, 7 * 60);
    failed(&mut d, "f", Trouble::Model, 7 * 60 + 1);
    assert!(
        d.offer(at(7 * 60 + 1), free()).is_some(),
        "after six hours it may ask again"
    );
}

#[test]
fn never_more_than_max_per_day() {
    let mut d = Detector::new(Rules::new(2));
    let mut offered = 0;
    for hour in [0, 7, 14] {
        let m = hour * 60;
        failed(&mut d, "a", Trouble::Model, m);
        failed(&mut d, "b", Trouble::Model, m + 1);
        if let Some(_offer) = d.offer(at(m + 1), free()) {
            offered += 1;
            d.declined(at(m + 1));
        }
    }
    assert_eq!(offered, 2, "the third within 24 hours is not offered");
    let m = 25 * 60;
    failed(&mut d, "a", Trouble::Model, m);
    failed(&mut d, "b", Trouble::Model, m + 1);
    assert!(d.offer(at(m + 1), free()).is_some(), "a day later");
}

#[test]
fn reports_already_sent_or_queued_count_towards_the_cap() {
    let mut d = Detector::new(Rules::new(2));
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 1);
    let full = Moment {
        reports_today: 2,
        ..free()
    };
    assert_eq!(d.offer(at(1), full), None);
    let room = Moment {
        reports_today: 1,
        ..free()
    };
    assert!(d.offer(at(1), room).is_some());
}

#[test]
fn a_report_clears_the_trouble() {
    let mut d = detector();
    failed(&mut d, "a", Trouble::Model, 0);
    d.reported(at(1));
    failed(&mut d, "b", Trouble::Model, 2);
    assert_eq!(d.offer(at(2), free()), None, "the first was reported");
}

#[test]
fn reasons_have_short_stable_words_and_plain_sentences() {
    let all = [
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
    for r in all {
        let short = r.short();
        assert!(!short.is_empty() && short.len() <= 40, "{r:?}: {short}");
        assert!(!short.contains(':'), "the title's separator: {short}");
        assert!(r.plain().ends_with('.'), "{r:?}");
    }
    assert_ne!(Reason::Crash.short(), Reason::Asked.short());
    assert_ne!(
        Reason::SameFailure(Trouble::StepLimit).short(),
        Reason::SameFailure(Trouble::Model).short()
    );
}
