//! The turn clock (`cc_assistant::timing::TurnClock`) joins the voice's and the
//! agent's stamps into one record per foreground turn: what he feels, from the
//! wake word to the first sound of the answer.

use cc_assistant::timing::TurnClock;
use cc_core::timing::StepTimes;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn a_spoken_turn_from_the_wake_word_to_the_end() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.wake_heard(t0);
    clock.wake_checked(ms(400));
    clock.listening(t0 + ms(20));
    clock.speech_ended(t0 + ms(2000));
    clock.transcribed("openai", ms(600));
    // A second round (he went on talking) is not the first round's time.
    clock.transcribed("openai", ms(700));
    clock.listened_more(ms(1500));
    clock.turn_checked(ms(200));
    clock.turn_checked(ms(100));
    clock.submitted(t0 + ms(5000));
    clock.started(t0 + ms(5002));
    clock.step(&StepTimes {
        model: ms(900),
        act: ms(100),
        paced: ms(1550),
        review: ms(0),
    });
    clock.first_token(t0 + ms(6400));
    clock.first_token(t0 + ms(6500));
    clock.step(&StepTimes {
        model: ms(1400),
        ..StepTimes::default()
    });
    clock.first_audio(t0 + ms(6900));
    clock.first_audio(t0 + ms(7000));
    let t = clock.finished(t0 + ms(9002)).expect("a turn ran");
    assert_eq!(t.id, 1);
    assert_eq!(t.wake_check, Some(ms(400)));
    assert_eq!(t.wake_to_listening, Some(ms(20)));
    assert_eq!(t.stt, Some(("openai", ms(600))));
    assert_eq!(t.more_listening, Some(ms(1500)));
    assert_eq!(t.turn_check, Some(ms(300)));
    assert_eq!(t.follow_up_check, None);
    assert_eq!(t.speech_end_to_transcript, Some(ms(3000)));
    assert_eq!(t.queued, Some(ms(2)));
    assert_eq!(t.first_token, Some(ms(1400)));
    assert_eq!(t.first_audio, Some(ms(1900)));
    assert_eq!(t.speech_end_to_first_audio, Some(ms(4900)));
    assert_eq!(t.steps, 2);
    assert_eq!(t.parts.model, ms(2300));
    assert_eq!(t.parts.paced, ms(1550));
    assert_eq!(t.parts.act, ms(100));
    assert_eq!(t.total, ms(4000));
}

#[test]
fn a_typed_turn_counts_from_its_start() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.started(t0);
    clock.first_token(t0 + ms(800));
    clock.step(&StepTimes {
        model: ms(900),
        ..StepTimes::default()
    });
    let t = clock.finished(t0 + ms(1000)).unwrap();
    assert_eq!(t.first_token, Some(ms(800)));
    assert_eq!(t.speech_end_to_transcript, None);
    assert_eq!(t.speech_end_to_first_audio, None);
    assert_eq!(t.wake_to_listening, None);
    assert_eq!(t.stt, None);
    assert_eq!(t.queued, None);
    assert_eq!(t.steps, 1);
    assert_eq!(t.total, ms(1000));
}

#[test]
fn turns_are_numbered_and_start_afresh() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.speech_ended(t0);
    clock.transcribed("whisper", ms(3000));
    clock.submitted(t0 + ms(3000));
    clock.started(t0 + ms(3000));
    let first = clock.finished(t0 + ms(4000)).unwrap();
    clock.started(t0 + ms(5000));
    let second = clock.finished(t0 + ms(5500)).unwrap();
    assert_eq!((first.id, second.id), (1, 2));
    assert_eq!(first.stt, Some(("whisper", ms(3000))));
    assert_eq!(
        second.stt, None,
        "the first turn's voice is not the second's"
    );
    assert_eq!(second.steps, 0);
    assert_eq!(second.total, ms(500));
}

#[test]
fn a_dropped_command_leaves_nothing_for_the_next_turn() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.wake_heard(t0);
    clock.listening(t0 + ms(10));
    clock.speech_ended(t0 + ms(900));
    clock.transcribed("openai", ms(500));
    clock.dropped();
    // A typed request afterwards.
    clock.started(t0 + ms(60_000));
    let t = clock.finished(t0 + ms(61_000)).unwrap();
    assert_eq!(t.wake_to_listening, None);
    assert_eq!(t.stt, None);
    assert_eq!(t.speech_end_to_transcript, None);
    assert_eq!(t.id, 1, "a dropped command is not a turn");
}

#[test]
fn a_follow_up_has_its_check() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.speech_ended(t0);
    clock.transcribed("openai", ms(500));
    clock.follow_up_checked(ms(800));
    clock.submitted(t0 + ms(1400));
    clock.started(t0 + ms(1400));
    clock.first_audio(t0 + ms(2400));
    let t = clock.finished(t0 + ms(3000)).unwrap();
    assert_eq!(t.follow_up_check, Some(ms(800)));
    assert_eq!(t.speech_end_to_first_audio, Some(ms(2400)));
    assert_eq!(t.first_audio, Some(ms(1000)));
}

#[test]
fn nothing_started_is_no_turn() {
    let clock = TurnClock::new();
    assert!(clock.finished(Instant::now()).is_none());
    clock.first_audio(Instant::now());
    assert!(clock.finished(Instant::now()).is_none());
}

#[test]
fn clones_share_one_clock() {
    let voice = TurnClock::new();
    let session = voice.clone();
    let t0 = Instant::now();
    voice.speech_ended(t0);
    voice.submitted(t0 + ms(700));
    session.started(t0 + ms(700));
    voice.first_audio(t0 + ms(1700));
    let t = session.finished(t0 + ms(2000)).unwrap();
    assert_eq!(t.speech_end_to_first_audio, Some(ms(1700)));
}

#[test]
fn a_later_recording_is_what_the_headline_counts_from() {
    // He said only the wake word, waited for the tock, then said the command:
    // speech to text and the headline are the command's, the wait between is
    // more listening.
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.wake_heard(t0);
    clock.listening(t0 + ms(10));
    clock.speech_ended(t0 + ms(800));
    clock.transcribed("openai", ms(400));
    clock.listened_more(ms(3500));
    clock.listening(t0 + ms(1300));
    clock.speech_ended(t0 + ms(4800));
    clock.transcribed("openai", ms(600));
    clock.submitted(t0 + ms(5400));
    clock.started(t0 + ms(5400));
    clock.first_audio(t0 + ms(6400));
    let t = clock.finished(t0 + ms(7000)).unwrap();
    assert_eq!(t.wake_to_listening, Some(ms(10)), "the first listening cue");
    assert_eq!(t.stt, Some(("openai", ms(600))), "the command's clip");
    assert_eq!(t.more_listening, Some(ms(3500)));
    assert_eq!(t.speech_end_to_transcript, Some(ms(600)));
    assert_eq!(t.speech_end_to_first_audio, Some(ms(1600)));
}

#[test]
fn stamps_no_turn_picked_up_soon_never_reach_a_later_one() {
    // A spoken request that went elsewhere (an extra assistant, a steering
    // note) and nobody dropped: a typed request much later is not timed
    // from his speech.
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.speech_ended(t0);
    clock.transcribed("openai", ms(500));
    clock.submitted(t0 + ms(600));
    clock.started(t0 + ms(1_200_000));
    let t = clock.finished(t0 + ms(1_201_000)).unwrap();
    assert_eq!(t.queued, None, "{t:?}");
    assert_eq!(t.speech_end_to_first_audio, None);
    assert_eq!(t.stt, None);
    assert_eq!(t.total, ms(1000));
}

#[test]
fn the_graded_wait_is_summed_as_extra_wait() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.speech_ended(t0);
    clock.turn_checked(ms(200));
    clock.waited(ms(900));
    clock.listened_more(ms(900));
    clock.turn_checked(ms(150));
    clock.waited(ms(700));
    clock.listened_more(ms(700));
    clock.submitted(t0 + ms(2000));
    clock.started(t0 + ms(2001));
    let t = clock.finished(t0 + ms(3000)).unwrap();
    assert_eq!(t.extra_wait, Some(ms(1600)));
    assert_eq!(t.more_listening, Some(ms(1600)));
    assert_eq!(t.carried_on, None);
}

#[test]
fn a_carried_on_turn_says_how_long_the_stopped_one_ran() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    // His command, cut off: sent, and its turn starts.
    clock.speech_ended(t0);
    clock.submitted(t0 + ms(600));
    clock.started(t0 + ms(601));
    // He goes on; the first turn is stopped and the joined words sent.
    clock.listening(t0 + ms(1500));
    clock.speech_ended(t0 + ms(3000));
    clock.transcribed("openai", ms(400));
    clock.carried_on(ms(2900));
    clock.submitted(t0 + ms(3500));
    clock.ended(t0 + ms(3501));
    clock.started(t0 + ms(3502));
    let t = clock.finished(t0 + ms(6000)).unwrap();
    assert_eq!(t.carried_on, Some(ms(2900)));
    assert_eq!(t.stt, Some(("openai", ms(400))));
    assert_eq!(t.speech_end_to_transcript, Some(ms(500)));
    // The stopped turn has its own record, without the carry-on.
    let stopped = clock.close();
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].carried_on, None);
}

#[test]
fn a_dropped_command_forgets_its_extra_wait() {
    let clock = TurnClock::new();
    clock.waited(ms(900));
    clock.carried_on(ms(1000));
    clock.dropped();
    clock.started(Instant::now());
    let t = clock.finished(Instant::now()).unwrap();
    assert_eq!((t.extra_wait, t.carried_on), (None, None));
}

#[test]
fn lines_held_for_him_count_for_the_turn_that_said_them() {
    let clock = TurnClock::new();
    let t0 = Instant::now();
    clock.submitted(t0);
    clock.started(t0 + ms(1));
    clock.held(ms(300));
    clock.held(ms(500));
    clock.first_audio(t0 + ms(2000));
    let t = clock.finished(t0 + ms(3000)).unwrap();
    assert_eq!(t.held, Some(ms(800)));
    // The next turn starts without it.
    clock.started(t0 + ms(4000));
    assert_eq!(clock.finished(t0 + ms(5000)).unwrap().held, None);
}
