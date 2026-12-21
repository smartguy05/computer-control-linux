//! When the detector must not ask: a question or reminder going on, the same
//! trouble again, the cool-down after a no, the daily cap, and after a report.

use super::*;

#[test]
fn never_while_a_question_a_reminder_or_a_turn_is_going_on() {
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
        Moment {
            turn: true,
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

#[test]
fn the_cool_down_and_the_offers_survive_a_restart() {
    let mut d = Detector::new(Rules::new(2));
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 1);
    assert!(d.offer(at(1), free()).is_some());
    d.declined(at(1));
    let kept = d.remembered();
    let json = serde_json::to_string(&kept).unwrap();
    let mut again = Detector::recalled(Rules::new(2), serde_json::from_str(&json).unwrap());
    failed(&mut again, "c", Trouble::Model, 5);
    failed(&mut again, "d", Trouble::Model, 6);
    assert_eq!(
        again.offer(at(6), free()),
        None,
        "still quiet after a restart"
    );

    // Offers that became no report still count after a restart.
    let mut d = Detector::new(Rules::new(1));
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 1);
    assert!(d.offer(at(1), free()).is_some());
    let mut again = Detector::recalled(Rules::new(1), d.remembered());
    failed(&mut again, "c", Trouble::Model, 2);
    failed(&mut again, "d", Trouble::Model, 3);
    assert_eq!(again.offer(at(3), free()), None, "the cap counts it");
    assert_eq!(
        Detector::recalled(Rules::new(1), Remembered::default()).remembered(),
        Remembered::default()
    );
}

#[test]
fn an_offer_that_sent_nothing_still_counts() {
    // `reported` is only for a report sent or queued (the outbox counts it);
    // otherwise the offer stays counted.
    let mut d = Detector::new(Rules::new(1));
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 1);
    assert!(d.offer(at(1), free()).is_some());
    d.not_sent(at(1));
    failed(&mut d, "c", Trouble::Model, 2);
    failed(&mut d, "d", Trouble::Model, 3);
    assert_eq!(d.offer(at(3), free()), None);
}

/// The clock was a year fast when offers were made and a no was said, then
/// it was put right: neither the cap nor the cool-down stays full for a year.
#[test]
fn offers_and_a_cool_down_from_a_clock_that_was_ahead_do_not_last() {
    let year = 365 * 24 * 60;
    let kept = Remembered {
        quiet_until: Some(at(year + 6 * 60)),
        offers: vec![at(year), at(year + 1), at(year + 2)],
    };
    let mut d = Detector::recalled(Rules::new(3), kept);
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 1);
    assert!(
        d.offer(at(2), free()).is_some(),
        "the clock is right again: {:?}",
        d.remembered()
    );
    // Offers a few seconds ahead (two clocks a little apart) still count.
    let kept = Remembered {
        quiet_until: None,
        offers: vec![at(1), at(1), at(1)],
    };
    let mut d = Detector::recalled(Rules::new(3), kept);
    failed(&mut d, "a", Trouble::Model, 0);
    failed(&mut d, "b", Trouble::Model, 0);
    assert_eq!(d.offer(at(0), free()), None);
}
