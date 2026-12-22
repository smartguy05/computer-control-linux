//! The pause keys (`voice.turn_send_at`, `voice.turn_wait_below`,
//! `voice.carry_on_ms`, `voice.adapt_pauses`): defaults that keep today's
//! behaviour without a profile (only the turn check's wait is graded), and
//! the eyes-free profile's choice for older speakers, who pause longer: the
//! carry-on and his learnt pace rather than a longer `silence_ms`, which every
//! command would pay.

use cc_core::config::{self, Config, Profile, profile_defaults};

fn parsed(text: &str) -> Config {
    config::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

#[test]
fn without_a_profile_only_the_turn_checks_wait_is_graded() {
    let v = Config::default().voice;
    // Today's pause rule, unchanged.
    assert_eq!(v.silence_ms, 900);
    assert_eq!(v.long_pause_ms, 1600);
    assert_eq!(v.thinking_pause_ms, 4000);
    // A clear command (0.8 and up) is sent at once; below 0.5 the full
    // thinking pause, as today; between, a short wait.
    assert_eq!(v.turn_send_at, 0.8);
    assert_eq!(v.turn_wait_below, 0.5);
    // Off: speech after a command is a steering note or needs the wake word.
    assert_eq!(v.carry_on_ms, 0);
    assert!(!v.adapt_pauses, "nothing learnt unless chosen");
}

#[test]
fn the_pause_keys_parse() {
    let c = parsed(
        "[voice]\nturn_send_at = 0.9\nturn_wait_below = 0.4\ncarry_on_ms = 3000\nadapt_pauses = true\n",
    );
    assert_eq!(c.voice.turn_send_at, 0.9);
    assert_eq!(c.voice.turn_wait_below, 0.4);
    assert_eq!(c.voice.carry_on_ms, 3000);
    assert!(c.voice.adapt_pauses);
}

#[test]
fn the_eyes_free_profile_carries_on_and_learns_his_pace() {
    let c = parsed("profile = \"eyes_free\"\n");
    // A slow speaker starts again later: five seconds to carry on.
    assert_eq!(c.voice.carry_on_ms, 5000);
    assert!(c.voice.adapt_pauses);
    // Not a longer fixed pause: that is paid on every command.
    assert_eq!(c.voice.silence_ms, 900);
    assert_eq!(c.voice.long_pause_ms, 1600);
    let table = profile_defaults(Profile::EyesFree);
    let voice = table["voice"].as_table().expect("a [voice] table");
    assert!(!voice.contains_key("silence_ms"));
    assert!(!voice.contains_key("long_pause_ms"));
    assert!(voice.contains_key("carry_on_ms"));
    assert!(voice.contains_key("adapt_pauses"));
}

#[test]
fn a_file_can_turn_the_profiles_carry_on_and_learning_off() {
    let c = parsed("profile = \"eyes_free\"\n[voice]\ncarry_on_ms = 0\nadapt_pauses = false\n");
    assert_eq!(c.voice.carry_on_ms, 0);
    assert!(!c.voice.adapt_pauses);
}
