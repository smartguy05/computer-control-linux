//! The boundary table for spoken adjustments: what is a command, and what is
//! an ordinary request that happens to share a word.

use super::*;
use VoiceCommand::*;
use cc_core::traits::RATE_RANGE;

#[test]
fn the_commands_are_recognised() {
    for (said, want) in [
        ("talk slower", Slower),
        ("Talk slower.", Slower),
        ("slower", Slower),
        ("slower please", Slower),
        ("speak more slowly", Slower),
        ("could you speak more slowly", Slower),
        ("slow down", Slower),
        ("Juniper, talk slower", Slower),
        ("faster", Faster),
        ("talk faster", Faster),
        ("speak a bit faster please", Faster),
        ("louder", Louder),
        ("speak up", Louder),
        ("a bit louder please", Louder),
        ("quieter", Quieter),
        ("not so loud", Quieter),
        ("say that again", Repeat),
        ("Say that again?", Repeat),
        ("repeat that", Repeat),
        ("can you repeat that", Repeat),
        ("what did you say", Repeat),
        ("shorter answers", Shorter),
        ("shorter answers please", Shorter),
        ("keep it short", Shorter),
    ] {
        assert_eq!(voice_command(said), Some(want), "{said:?}");
    }
}

#[test]
fn ordinary_requests_are_not_hijacked() {
    for said in [
        "play it louder on YouTube",
        "make the text bigger",
        "say that again in French",
        "turn the volume up on the video",
        "make the music quieter",
        "repeat that email to Sarah",
        "repeat the last search",
        "my internet is slower than usual",
        "is my computer slower today",
        "write a shorter version of this email",
        "faster route to the station",
        "what's on my screen",
        "slower traffic keep right",
        "",
        "   ",
    ] {
        assert_eq!(voice_command(said), None, "{said:?}");
    }
}

#[test]
fn slower_and_faster_step_within_range() {
    let mut t = Tuning::new(0.9);
    assert_eq!(t.rate, 0.9);
    assert_eq!(t.gain, 1.0);
    assert!(!t.short);
    let line = t.apply(Slower).expect("an acknowledgement");
    assert!(line.to_lowercase().contains("slow"), "{line}");
    assert!((t.rate - 0.8).abs() < 1e-4);
    let line = t.apply(Faster).unwrap();
    assert!((t.rate - 0.9).abs() < 1e-4, "{line}");
    let mut t = Tuning::new(RATE_RANGE.0);
    let line = t.apply(Slower).unwrap();
    assert_eq!(t.rate, RATE_RANGE.0, "never below the range");
    assert!(line.to_lowercase().contains("already"), "{line}");
    let mut t = Tuning::new(RATE_RANGE.1);
    t.apply(Faster);
    assert_eq!(t.rate, RATE_RANGE.1);
    assert_eq!(Tuning::new(9.0).rate, RATE_RANGE.1, "the config is clamped");
}

#[test]
fn louder_and_quieter_stay_within_safe_bounds() {
    let mut t = Tuning::new(1.0);
    t.apply(Louder);
    assert!((t.gain - 1.25).abs() < 1e-4);
    for _ in 0..20 {
        t.apply(Louder);
    }
    assert_eq!(t.gain, GAIN_RANGE.1, "never past the safe maximum");
    let line = t.apply(Louder).unwrap();
    assert!(line.to_lowercase().contains("already"), "{line}");
    for _ in 0..20 {
        t.apply(Quieter);
    }
    assert_eq!(t.gain, GAIN_RANGE.0, "never silent");
}

#[test]
fn repeat_changes_nothing_and_shorter_is_remembered() {
    let mut t = Tuning::new(1.0);
    let before = t.clone();
    assert_eq!(t.apply(Repeat), None);
    assert_eq!(t, before);
    assert!(t.apply(Shorter).is_some());
    assert!(t.short);
}
