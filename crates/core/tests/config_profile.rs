//! `profile = "eyes_free"` (SPEC §3): defaults for the keys the file does not
//! set, explicit values winning, a new install unchanged, and the new shared
//! keys (`voice.speech_rate`, `narrate_steps`, `cues`, `ui.big_key`, …).

use cc_core::config::{
    self, ApproveBy, Config, ConfirmPolicy, Profile, TtsEngine, TurnCheck, profile_defaults,
};
use cc_core::{Pace, session::AgentSettings};
use std::path::PathBuf;

fn parsed(text: &str) -> Config {
    config::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

const EYES_FREE: &str = "profile = \"eyes_free\"\n";

#[test]
fn the_profile_supplies_every_value_in_the_table() {
    let c = parsed(EYES_FREE);
    assert_eq!(c.profile, Some(Profile::EyesFree));
    let v = &c.voice;
    assert!(v.wake, "no button to find");
    assert!(v.greet);
    assert_eq!(v.follow_up_ms, 30_000);
    assert_eq!(v.turn_check, TurnCheck::IfKey, "only with an OpenAI key");
    assert_eq!(v.cue_volume, 1.5);
    assert_eq!(v.tts, TtsEngine::OpenAi);
    assert_eq!(v.tts_style, "calm, clear, unhurried");
    assert_eq!(v.speech_rate, 0.9);
    assert!(v.narrate);
    assert!(v.narrate_steps);
    assert!(v.describe_for_listening);
    assert!(v.spoken_adjustments, "\"talk slower\" answered here");
    assert!(v.cues);
    assert!(v.state_cues, "the state is told by ear");
    assert_eq!(v.idle_reminder_minutes, 0, "the reminder stays off");
    let k = &c.control;
    assert!(k.screen_context);
    assert!(k.allow_actions);
    assert_eq!(k.confirm_policy(), ConfirmPolicy::Risky);
    assert_eq!(k.approve_by, ApproveBy::Voice);
    assert_eq!(k.pace, Pace::Guided);
    assert!(c.memory.learn);
    assert_eq!(c.ui.big_key, "Scroll_Lock");
    assert_eq!(c.ui.scale, 2.0);
    assert!(c.ui.high_contrast);
}

#[test]
fn the_profile_never_lowers_the_pauses() {
    // Slow speech with pauses must not be cut off: the profile leaves them alone.
    let c = parsed(EYES_FREE);
    let d = Config::default();
    assert_eq!(c.voice.silence_ms, d.voice.silence_ms);
    assert_eq!(c.voice.long_pause_ms, d.voice.long_pause_ms);
    let table = profile_defaults(Profile::EyesFree);
    let voice = table["voice"].as_table().expect("a [voice] table");
    assert!(!voice.contains_key("silence_ms"));
    assert!(!voice.contains_key("long_pause_ms"));
    // A file's own longer pauses are kept.
    let c = parsed("profile = \"eyes_free\"\n[voice]\nsilence_ms = 1500\n");
    assert_eq!(c.voice.silence_ms, 1500);
}

#[test]
fn an_explicit_value_in_the_file_wins_over_the_profile() {
    let c = parsed("profile = \"eyes_free\"\n[voice]\nwake = false\n");
    assert!(!c.voice.wake, "explicit false stays false");
    // The rest of the profile still applies, in the same and other tables.
    assert!(c.voice.narrate_steps);
    assert_eq!(c.control.approve_by, ApproveBy::Voice);

    let c = parsed(
        "profile = \"eyes_free\"\n[voice]\nturn_check = false\ntts = \"piper\"\nspeech_rate = 1.0\n\
         [control]\nallow_actions = false\napprove_by = \"card\"\nconfirm = \"every\"\n\
         [memory]\nlearn = false\n[ui]\nbig_key = \"\"\n",
    );
    assert_eq!(c.voice.turn_check, TurnCheck::Off);
    assert_eq!(c.voice.tts, TtsEngine::Piper);
    assert_eq!(
        c.voice.speech_rate, 1.0,
        "a value equal to the default still wins"
    );
    assert!(!c.control.allow_actions);
    assert_eq!(c.control.approve_by, ApproveBy::Card);
    assert_eq!(c.control.confirm_policy(), ConfirmPolicy::Every);
    assert!(!c.memory.learn);
    assert_eq!(c.ui.big_key, "", "an empty value is explicit too");
}

#[test]
fn the_legacy_confirm_switch_in_the_file_wins_over_the_profile() {
    // `confirm_each_step` is used only when `confirm` is not set: a file that
    // says it must not be overruled by the profile's `confirm = "risky"`.
    let c = parsed("profile = \"eyes_free\"\n[control]\nconfirm_each_step = true\n");
    assert_eq!(c.control.confirm_policy(), ConfirmPolicy::Every);
}

#[test]
fn without_the_profile_a_file_parses_exactly_as_before() {
    for text in [
        "",
        "[voice]\nwake = true\n",
        "[control]\nconfirm = \"risky\"\nreview_seconds = 5\n",
        include_str!("../../../packaging/config.example.toml"),
    ] {
        let old: Config = toml::from_str(text).unwrap();
        assert_eq!(parsed(text), old, "{text:?}");
        assert_eq!(old.profile, None);
    }
    assert_eq!(parsed(""), Config::default());
}

#[test]
fn an_unknown_profile_is_an_error() {
    assert!(config::parse("profile = \"nope\"\n").is_err());
    assert!(config::parse("profile = 3\n").is_err());
}

#[test]
fn a_new_install_is_unchanged_by_the_profile_existing() {
    let c = Config::default();
    assert_eq!(c.profile, None, "the profile is opt-in");
    assert!(!c.control.screen_context);
    assert!(!c.control.allow_actions);
    assert_eq!(c.control.confirm_policy(), ConfirmPolicy::Every);
    assert_eq!(c.control.approve_by, ApproveBy::Card);
    assert!(!c.voice.wake);
    assert_eq!(c.voice.tts, TtsEngine::Piper);
    assert_eq!(c.voice.turn_check, TurnCheck::Off);
    assert!(!c.memory.learn);
    assert!(!c.memory.gnome_recents);
    assert!(c.privacy.sensitive_apps.is_empty());
    assert!(!c.report.enabled);
    // The new keys are off or neutral.
    assert_eq!(c.voice.speech_rate, 1.0);
    assert!(!c.voice.narrate_steps);
    assert!(!c.voice.describe_for_listening);
    assert!(
        !c.voice.spoken_adjustments,
        "\"louder\" and \"pardon\" reach the model without the profile"
    );
    assert!(c.voice.cues);
    assert!(
        !c.voice.state_cues,
        "no new tones or \"still working\" without the profile"
    );
    assert_eq!(c.voice.idle_reminder_minutes, 0);
    assert_eq!(c.ui.big_key, "", "no big key unless chosen");
    assert_eq!(
        c.ui.stop_hotkey, "<Super><Alt>Escape",
        "cclinux's stop key today"
    );
    assert_eq!(c.ui.scale, 1.0);
    assert!(!c.ui.high_contrast);
    // Nothing about a profile is written into a saved default config.
    let text = toml::to_string_pretty(&c).unwrap();
    assert!(!text.contains("profile"), "{text}");
}

#[test]
fn the_profile_round_trips_through_a_saved_file() {
    let c = parsed(EYES_FREE);
    let text = toml::to_string_pretty(&c).unwrap();
    assert!(text.contains("profile = \"eyes_free\""), "{text}");
    assert_eq!(parsed(&text), c);
}

#[test]
fn turn_check_is_written_as_a_bool_or_if_key() {
    let read = |v: &str| {
        parsed(&format!("[voice]\nturn_check = {v}\n"))
            .voice
            .turn_check
    };
    assert_eq!(read("true"), TurnCheck::On);
    assert_eq!(read("false"), TurnCheck::Off);
    assert_eq!(read("\"if_key\""), TurnCheck::IfKey);
    assert!(config::parse("[voice]\nturn_check = \"maybe\"\n").is_err());
}

#[test]
fn turn_check_if_key_needs_the_key() {
    assert!(TurnCheck::IfKey.wanted(true));
    assert!(!TurnCheck::IfKey.wanted(false), "no key: off, no warning");
    assert!(TurnCheck::On.wanted(true));
    assert!(!TurnCheck::Off.wanted(true));
    // `On` without a key cannot run either; the assistant warns about it.
    assert!(!TurnCheck::On.wanted(false));
}

#[test]
fn load_from_applies_the_profile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "profile = \"eyes_free\"\n[voice]\nwake = false\n").unwrap();
    let c = config::load_from(&path).unwrap();
    assert_eq!(c.control.approve_by, ApproveBy::Voice);
    assert!(!c.voice.wake);
}

#[test]
fn the_config_file_can_be_named_by_an_environment_variable() {
    assert_eq!(cc_core::app::current().env_var("CONFIG"), "CCLINUX_CONFIG");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mine.toml");
    assert_eq!(
        config::config_path_from(Some(path.clone().into_os_string())).unwrap(),
        path
    );
    // Unset or blank: the usual file, no change in behaviour.
    let usual = config::config_dir().unwrap().join("config.toml");
    assert_eq!(config::config_path_from(None).unwrap(), usual);
    assert_eq!(config::config_path_from(Some("".into())).unwrap(), usual);
    assert_eq!(config::config_path_from(Some("  ".into())).unwrap(), usual);
    let home = config::config_path_from(Some("~/cc.toml".into())).unwrap();
    assert_eq!(home, cc_core::home::expand_home("~/cc.toml"));
    assert!(home.is_absolute());
    // The file it names is the one read.
    std::fs::write(&path, "[voice]\nwake = true\n").unwrap();
    let named: PathBuf = config::config_path_from(Some(path.into_os_string())).unwrap();
    assert!(config::load_from(&named).unwrap().voice.wake);
}

#[test]
fn printing_the_config_says_the_profile_is_on() {
    let on = config::describe(&parsed(EYES_FREE));
    assert!(on.contains("eyes_free"), "{on}");
    assert!(
        on.lines().next().unwrap().starts_with('#'),
        "headed by a comment: {on}"
    );
    // The resolved values, not just the one key.
    assert!(on.contains("approve_by = \"voice\""), "{on}");
    assert!(on.contains("narrate_steps = true"), "{on}");
    // It is still a config file.
    assert_eq!(parsed(&on), parsed(EYES_FREE));
    let off = config::describe(&Config::default());
    assert!(!off.contains("profile"), "{off}");
    assert_eq!(parsed(&off), Config::default());
}

#[test]
fn describing_for_a_listener_reaches_the_agent() {
    assert!(!AgentSettings::from(&Config::default()).listener);
    assert!(AgentSettings::from(&parsed(EYES_FREE)).listener);
    let c = parsed("[voice]\ndescribe_for_listening = true\n");
    assert!(AgentSettings::from(&c).listener);
    let c = parsed("profile = \"eyes_free\"\n[voice]\ndescribe_for_listening = false\n");
    assert!(!AgentSettings::from(&c).listener);
}

#[test]
fn speech_rate_and_pauses_parse() {
    let c = parsed(
        "[voice]\nspeech_rate = 0.8\nnarrate_steps = true\ncues = false\nidle_reminder_minutes = 30\n\
         [ui]\nbig_key = \"F13\"\nstop_hotkey = \"<Ctrl>Escape\"\nscale = 1.5\nhigh_contrast = true\n",
    );
    assert_eq!(c.voice.speech_rate, 0.8);
    assert!(c.voice.narrate_steps);
    assert!(!c.voice.cues);
    assert_eq!(c.voice.idle_reminder_minutes, 30);
    assert_eq!(c.ui.big_key, "F13");
    assert_eq!(c.ui.stop_hotkey, "<Ctrl>Escape");
    assert_eq!(c.ui.scale, 1.5);
    assert!(c.ui.high_contrast);
}
