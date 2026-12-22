//! `Vad::take_pause`: the pauses he went on talking after, for learning his
//! pace (`voice.adapt_pauses`).

use super::*;

fn tone(ms: u32, amp: f32) -> Vec<i16> {
    (0..16 * ms)
        .map(|i| ((i as f32 * 0.3).sin() * amp * 32767.0) as i16)
        .collect()
}

/// `speech_ms` of talking, `pause_ms` of quiet, then `again_ms` of talking.
fn talk_pause_talk(speech_ms: u32, pause_ms: u32, again_ms: u32) -> Vad {
    let mut vad = Vad::new(VadConfig::default());
    for _ in 0..speech_ms / 20 {
        vad.push(&tone(20, 0.3));
    }
    for _ in 0..pause_ms / 20 {
        vad.push(&tone(20, 0.001));
    }
    for _ in 0..again_ms / 20 {
        vad.push(&tone(20, 0.3));
    }
    vad
}

#[test]
fn a_pause_he_went_on_after_is_measured_once() {
    let mut vad = talk_pause_talk(1000, 600, 200);
    let pause = vad.take_pause().expect("a pause");
    assert!((580..=620).contains(&pause), "{pause}");
    assert_eq!(vad.take_pause(), None, "told once");
}

#[test]
fn a_gap_between_words_is_not_a_pause() {
    let mut vad = talk_pause_talk(1000, 100, 200);
    assert_eq!(vad.take_pause(), None);
}

#[test]
fn a_pause_that_ended_the_utterance_is_not_one_he_went_on_after() {
    // 1 s of quiet ends it (900 ms): the speech after is a new utterance.
    let mut vad = Vad::new(VadConfig::default());
    for _ in 0..50 {
        vad.push(&tone(20, 0.3));
    }
    let ended = (0..50).any(|_| vad.push(&tone(20, 0.001)) == VadEvent::SpeechEnd);
    assert!(ended);
    assert_eq!(vad.take_pause(), None);
    for _ in 0..20 {
        vad.push(&tone(20, 0.3));
    }
    assert_eq!(vad.take_pause(), None, "the start of speech is not a pause");
}

#[test]
fn only_the_latest_pause_is_kept() {
    let mut vad = talk_pause_talk(1000, 400, 300);
    for _ in 0..35 {
        vad.push(&tone(20, 0.001));
    }
    for _ in 0..10 {
        vad.push(&tone(20, 0.3));
    }
    let pause = vad.take_pause().expect("a pause");
    assert!((680..=720).contains(&pause), "{pause}");
}

/// [`talk_pause_talk`] with a long-pause rule after 2 s of talking.
fn with_long_rule(speech_ms: u32, pause_ms: u32) -> Vad {
    let mut vad = Vad::new(VadConfig {
        long_silence_ms: 1600,
        ..VadConfig::default()
    });
    for _ in 0..speech_ms / 20 {
        vad.push(&tone(20, 0.3));
    }
    for _ in 0..pause_ms / 20 {
        vad.push(&tone(20, 0.001));
    }
    for _ in 0..10 {
        vad.push(&tone(20, 0.3));
    }
    vad
}

#[test]
fn a_pause_the_long_rule_governs_is_not_one_for_the_short_silence() {
    // After 2 s of talking a pause ends it only at 1.6 s: such pauses never
    // cut him off, so they must not lengthen the short silence.
    assert_eq!(with_long_rule(2500, 1000).take_pause(), None);
    // Before 2 s the short silence ends it: that pause counts.
    let pause = with_long_rule(1000, 600).take_pause().expect("a pause");
    assert!((580..=620).contains(&pause), "{pause}");
}
