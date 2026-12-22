//! The one switch must not fail silently: an unknown profile name is a config
//! error that lists the valid names, and a `profile` key inside a table (TOML
//! puts a line after `[voice]` in that table) is a warning the user is shown,
//! while the file still loads as before.

use cc_core::config::{self, Config, Profile};

fn error(text: &str) -> String {
    match config::parse(text) {
        Ok(c) => panic!("{text:?} should not parse: {c:?}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn an_unknown_profile_name_is_an_error_naming_the_valid_ones() {
    for text in [
        "profile = \"eyesfree\"\n",
        "profile = \"Eyes_Free\"\n",
        "profile = \"eyes-free\"\n",
        "profile = \"\"\n",
        "profile = true\n",
        "profile = 1\n",
    ] {
        let why = error(text);
        assert!(why.contains("profile"), "{text:?}: {why}");
        assert!(
            why.contains("\"eyes_free\""),
            "{text:?} names the valid profiles: {why}"
        );
    }
}

#[test]
fn a_known_profile_at_the_top_has_no_warning() {
    let c = config::parse("profile = \"eyes_free\"\n[voice]\nwake = false\n").unwrap();
    assert_eq!(c.profile, Some(Profile::EyesFree));
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert!(config::parse("").unwrap().warnings.is_empty());
}

#[test]
fn a_profile_inside_a_table_is_a_warning_and_the_file_still_loads() {
    for (text, table) in [
        (
            "[voice]\nwake = false\nprofile = \"eyes_free\"\n",
            "[voice]",
        ),
        // Appended at the end of the example config, which ends in [ui].
        ("[ui]\nscale = 1.0\nprofile = \"eyes_free\"\n", "[ui]"),
        ("[report]\nprofile = \"eyes_free\"\n", "[report]"),
        (
            "[model.tuning]\nprofile = \"eyes_free\"\n",
            "[model.tuning]",
        ),
        // Misspelled too: still told where it belongs.
        ("[voice]\nprofile = \"eyesfree\"\n", "[voice]"),
    ] {
        let c = config::parse(text).unwrap_or_else(|e| panic!("{text:?} must still load: {e}"));
        assert_eq!(c.profile, None, "{text:?}: ignored, as before");
        assert_eq!(c.warnings.len(), 1, "{text:?}: {:?}", c.warnings);
        let w = &c.warnings[0];
        assert!(w.contains(table), "{text:?} names its table: {w}");
        assert!(
            w.contains("top of the file"),
            "{text:?} says where it goes: {w}"
        );
    }
}

#[test]
fn warnings_are_not_settings() {
    let c = config::parse("[voice]\nprofile = \"eyes_free\"\n").unwrap();
    let shown = config::describe(&c);
    assert!(
        shown.starts_with("# Warning: `profile` under [voice]"),
        "shown as a comment: {shown}"
    );
    assert!(!shown.contains("warnings ="), "{shown}");
    // Written back, the file has no trace of them.
    let text = toml::to_string(&c).unwrap();
    let back: Config = config::parse(&text).unwrap();
    assert!(back.warnings.is_empty());
}

#[test]
fn a_type_error_in_a_file_without_the_profile_keeps_its_line() {
    // As before the profile: the error names the line and shows the text.
    let why = error("[voice]\nwake = true\ncue_volume = \"loud\"\n");
    assert!(why.contains("line 3"), "{why}");
    assert!(why.contains("cue_volume = \"loud\""), "{why}");
}

/// The example config with its `profile` line uncommented, as it says to do.
fn example_with_the_profile() -> Config {
    let text = include_str!("../../../packaging/config.example.toml");
    let line = "# profile = \"eyes_free\"\n";
    assert!(text.contains(line), "the example has the commented line");
    config::parse(&text.replacen(line, "profile = \"eyes_free\"\n", 1)).unwrap()
}

#[test]
fn uncommenting_the_profile_in_the_example_turns_on_what_it_says() {
    let c = example_with_the_profile();
    let p = config::parse("profile = \"eyes_free\"\n").unwrap();
    assert_eq!(c.profile, Some(Profile::EyesFree));
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    // Every key the profile supplies takes the profile's value: the example
    // sets none of them.
    let ours = toml::Value::try_from(&c).unwrap();
    let theirs = toml::Value::try_from(&p).unwrap();
    for (table, keys) in config::profile_defaults(Profile::EyesFree) {
        for key in keys.as_table().unwrap().keys() {
            assert_eq!(
                ours[&table][key], theirs[&table][key],
                "[{table}] {key} in the example overrides the profile"
            );
        }
    }
}
#[test]
fn spoken_adjustments_are_opt_in_and_on_in_the_profile() {
    assert!(!Config::default().voice.spoken_adjustments);
    let c = config::parse("profile = \"eyes_free\"\n").unwrap();
    assert!(c.voice.spoken_adjustments);
    let c = config::parse("profile = \"eyes_free\"\n[voice]\nspoken_adjustments = false\n");
    assert!(!c.unwrap().voice.spoken_adjustments);
}
