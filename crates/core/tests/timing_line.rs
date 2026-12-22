//! The `turn timing:` line (`cc_core::timing::TurnTiming::line`): fixed labels in
//! a fixed order, whole milliseconds, absent parts left out, and readable back
//! by the `timings` reader.

use cc_core::timing::summary;
use cc_core::timing::{PREFIX, StepTimes, TurnTiming};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn spoken() -> TurnTiming {
    TurnTiming {
        id: 3,
        wake_check: Some(ms(400)),
        wake_to_listening: Some(ms(20)),
        stt: Some(("openai", ms(640))),
        more_listening: Some(ms(0)),
        turn_check: Some(ms(210)),
        extra_wait: Some(ms(850)),
        follow_up_check: None,
        carried_on: None,
        speech_end_to_transcript: Some(ms(900)),
        queued: Some(ms(2)),
        first_token: Some(ms(1400)),
        first_audio: Some(ms(1900)),
        held: None,
        speech_end_to_first_audio: Some(ms(2800)),
        steps: 2,
        parts: StepTimes {
            model: ms(2300),
            act: ms(140),
            paced: ms(1550),
            review: ms(0),
        },
        total: Duration::from_micros(4_100_900),
    }
}

#[test]
fn a_spoken_turn_has_every_part_in_order() {
    assert_eq!(
        spoken().line(),
        "turn timing: id 3, wake check 400 ms, wake to listening 20 ms, stt openai 640 ms, \
         more listening 0 ms, turn check 210 ms, extra wait 850 ms, speech end to transcript 900 ms, \
         queued 2 ms, \
         first token 1400 ms, first audio 1900 ms, speech end to first audio 2800 ms, steps 2, \
         model 2300 ms, act 140 ms, paced 1550 ms, review 0 ms, total 4100 ms"
    );
}

#[test]
fn a_typed_turn_leaves_the_voice_parts_out() {
    let typed = TurnTiming {
        id: 1,
        first_token: Some(ms(900)),
        steps: 1,
        parts: StepTimes {
            model: ms(900),
            ..StepTimes::default()
        },
        total: ms(950),
        ..TurnTiming::default()
    };
    assert_eq!(
        typed.line(),
        "turn timing: id 1, first token 900 ms, steps 1, model 900 ms, act 0 ms, paced 0 ms, \
         review 0 ms, total 950 ms"
    );
}

#[test]
fn a_follow_up_says_how_long_its_check_took() {
    let t = TurnTiming {
        id: 9,
        stt: Some(("whisper", ms(3100))),
        follow_up_check: Some(ms(800)),
        ..TurnTiming::default()
    };
    let line = t.line();
    assert!(
        line.contains("stt whisper 3100 ms, follow-up check 800 ms"),
        "{line}"
    );
}

#[test]
fn a_carried_on_turn_says_so_after_the_checks() {
    // He went on talking after his command was sent: the first turn ran 1200 ms
    // before it was stopped and the joined words sent.
    let t = TurnTiming {
        id: 4,
        stt: Some(("openai", ms(500))),
        turn_check: Some(ms(200)),
        extra_wait: Some(ms(900)),
        carried_on: Some(ms(1200)),
        speech_end_to_transcript: Some(ms(1700)),
        ..TurnTiming::default()
    };
    let line = t.line();
    assert!(
        line.contains("turn check 200 ms, extra wait 900 ms, carried on 1200 ms, speech end to transcript 1700 ms"),
        "{line}"
    );
    // `fields` reads only logged INFO lines.
    let logged = format!("2026-12-22T10:00:00.123Z  INFO cc_assistant::timing: {line}");
    let fields = summary::fields(&logged).expect("a timing line");
    let get = |name: &str| fields.iter().find(|(n, _)| n == name).map(|(_, v)| *v);
    assert_eq!(get("extra wait"), Some(900));
    assert_eq!(get("carried on"), Some(1200));
}

#[test]
fn a_turn_without_a_wait_or_a_carry_on_leaves_both_out() {
    let line = TurnTiming {
        id: 2,
        turn_check: Some(ms(200)),
        ..TurnTiming::default()
    }
    .line();
    assert!(!line.contains("extra wait"), "{line}");
    assert!(!line.contains("carried on"), "{line}");
}

#[test]
fn the_line_starts_with_the_prefix_and_reads_back() {
    let line = spoken().line();
    assert!(line.starts_with(PREFIX));
    let logged = format!("2026-12-22T10:00:00.123Z  INFO cc_assistant::timing: {line}");
    let fields = summary::fields(&logged).expect("a timing line");
    let get = |name: &str| fields.iter().find(|(n, _)| n == name).map(|(_, v)| *v);
    assert_eq!(get("speech end to first audio"), Some(2800));
    assert_eq!(get("stt openai"), Some(640));
    assert_eq!(get("steps"), Some(2));
    assert_eq!(get("total"), Some(4100));
    assert_eq!(get("id"), None, "the id is not a measurement");
}

#[test]
fn a_problem_report_keeps_turn_timing_lines() {
    let logged = format!(
        "2026-12-22T10:00:00.123Z  INFO cc_assistant::timing: {}",
        spoken().line()
    );
    assert_eq!(
        cc_core::report::log::shareable(&logged).as_deref(),
        Some(logged.as_str())
    );
}

#[test]
fn lines_held_back_while_he_went_on_are_timed() {
    // Our first sound waited 800 ms for him to finish going on.
    let t = TurnTiming {
        id: 5,
        first_audio: Some(ms(2500)),
        held: Some(ms(800)),
        ..TurnTiming::default()
    };
    let line = t.line();
    assert!(
        line.contains("first audio 2500 ms, held for him 800 ms"),
        "{line}"
    );
    let logged = format!("2026-12-22T10:00:00.123Z  INFO cc_assistant::timing: {line}");
    let fields = summary::fields(&logged).expect("a timing line");
    assert!(fields.iter().any(|(n, v)| n == "held for him" && *v == 800));
    let none = TurnTiming::default().line();
    assert!(!none.contains("held"), "{none}");
}
