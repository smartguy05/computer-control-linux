//! Reading the config for the settings window: each entry's value in effect,
//! where it comes from, and whether the file's text for it counts.

use cc_core::config::{Config, Profile};
use cc_core::settings::read::read;
use cc_core::settings::{Source, Value, entries};

#[test]
fn without_a_file_everything_is_the_default() {
    let r = read(None).unwrap();
    assert_eq!(r.profile, None);
    for e in entries() {
        let c = r.get(e.key).unwrap_or_else(|| panic!("{} is read", e.key));
        assert_eq!(c.source, Source::Default, "{}", e.key);
        assert_eq!(c.problem, None, "{}", e.key);
        assert!(!c.over_profile, "{}", e.key);
    }
    let d = Config::default();
    assert_eq!(
        r.get("voice.silence_ms").unwrap().value,
        Value::Whole(d.voice.silence_ms.into())
    );
    assert_eq!(
        r.get("control.allow_actions").unwrap().value,
        Value::Bool(false)
    );
    assert_eq!(
        r.get("privacy.sensitive_apps").unwrap().value,
        Value::List(vec![])
    );
    assert_eq!(
        r.get("control.confirm").unwrap().value,
        Value::Text("every".into()),
        "the policy in effect, though the key is unset"
    );
    assert_eq!(r.get("voice.turn_check").unwrap().value, Value::Bool(false));
}

#[test]
fn a_key_the_file_sets_comes_from_the_file() {
    let r = read(Some(
        "[voice]\nsilence_ms = 1200\n\n[privacy]\nsensitive_apps = [\"org.signal.Signal\"]\n",
    ))
    .unwrap();
    let c = r.get("voice.silence_ms").unwrap();
    assert_eq!(
        (c.value.clone(), c.source),
        (Value::Whole(1200), Source::File)
    );
    assert_eq!(
        r.get("privacy.sensitive_apps").unwrap().value,
        Value::List(vec!["org.signal.Signal".into()])
    );
    assert_eq!(r.get("voice.wake").unwrap().source, Source::Default);
}

#[test]
fn the_profile_supplies_what_the_file_does_not_set() {
    let r = read(Some(
        "profile = \"eyes_free\"\n\n[voice]\nwake = false\nsilence_ms = 1200\n",
    ))
    .unwrap();
    assert_eq!(r.profile, Some(Profile::EyesFree));
    let greet = r.get("voice.state_cues").unwrap();
    assert_eq!(
        (greet.value.clone(), greet.source),
        (Value::Bool(true), Source::Profile)
    );
    let wake = r.get("voice.wake").unwrap();
    assert_eq!(
        (wake.value.clone(), wake.source),
        (Value::Bool(false), Source::File)
    );
    assert!(
        wake.over_profile,
        "the file switches the profile's wake word off"
    );
    let silence = r.get("voice.silence_ms").unwrap();
    assert!(!silence.over_profile, "the profile does not set silence_ms");
    assert_eq!(
        r.get("voice.turn_check").unwrap().value,
        Value::Text("if_key".into())
    );
    assert_eq!(
        r.get("control.confirm").unwrap().value,
        Value::Text("risky".into())
    );
}

#[test]
fn decimals_read_as_the_file_writes_them() {
    let r = read(Some("profile = \"eyes_free\"\n")).unwrap();
    assert_eq!(
        r.get("voice.speech_rate").unwrap().value,
        Value::Decimal(0.9)
    );
    let r = read(Some("[voice]\nwake_threshold = 0.55\n")).unwrap();
    assert_eq!(
        r.get("voice.wake_threshold").unwrap().value,
        Value::Decimal(0.55)
    );
    let r = read(None).unwrap();
    assert_eq!(
        r.get("voice.wake_threshold").unwrap().value,
        Value::Decimal(0.45),
        "the default too, not its f32"
    );
}

#[test]
fn the_legacy_confirm_switch_counts_as_the_files() {
    let r = read(Some("[control]\nconfirm_each_step = false\n")).unwrap();
    let c = r.get("control.confirm").unwrap();
    assert_eq!(
        (c.value.clone(), c.source),
        (Value::Text("never".into()), Source::File)
    );
}

#[test]
fn a_wrong_value_is_a_problem_of_its_entry_and_the_rest_still_reads() {
    let r = read(Some(
        "[voice]\nsilence_ms = \"slow\"\nwake = true\n\n[control]\nconfirm = \"sometimes\"\n",
    ))
    .unwrap();
    let silence = r.get("voice.silence_ms").unwrap();
    let why = silence
        .problem
        .as_deref()
        .expect("silence_ms has a problem");
    assert!(!why.contains("invalid type"), "plain words: {why}");
    assert_eq!(
        silence.value,
        Value::Whole(Config::default().voice.silence_ms.into()),
        "what it is without the bad line"
    );
    assert!(r.get("control.confirm").unwrap().problem.is_some());
    let wake = r.get("voice.wake").unwrap();
    assert_eq!(
        (wake.value.clone(), wake.problem.clone()),
        (Value::Bool(true), None)
    );
}

#[test]
fn a_file_that_is_not_toml_or_names_no_profile_is_an_error() {
    assert!(read(Some("[voice\nwake = true\n")).is_err());
    let err = read(Some("profile = \"eyes_closed\"\n")).unwrap_err();
    assert!(err.to_string().contains("eyes_free"), "{err}");
}

#[test]
fn unknown_keys_and_misplaced_profiles_do_not_stop_the_reading() {
    let r = read(Some(
        "[voice]\nprofile = \"eyes_free\"\nmystery = 3\nwake = true\n",
    ))
    .unwrap();
    assert_eq!(r.profile, None);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
    assert_eq!(r.get("voice.wake").unwrap().value, Value::Bool(true));
}
