//! The form's eyes-free profile switch: choosing or leaving it, and showing
//! which values it supplies.

mod settings_common;

use cc_core::config::{Profile, parse};
use cc_core::settings::form::Outcome;
use cc_core::settings::{Form, Input, Source, Value};
use settings_common::{MockKeys, config_file, now};

#[test]
fn choosing_the_profile_shows_what_it_supplies_before_saving() {
    let keys = MockKeys::default();
    let mut f = Form::new(Some("[voice]\nwake = false\n"), &keys).unwrap();
    assert_eq!(f.profile().profile, None);
    assert!(f.profile().supplies.is_empty());
    f.set_profile(Some(Profile::EyesFree));
    let p = f.profile();
    assert!(p.dirty && p.profile == Some(Profile::EyesFree));
    assert!(!p.help.is_empty());
    let supplied: Vec<&str> = p.supplies.iter().map(|(e, _)| e.key).collect();
    assert!(supplied.contains(&"voice.state_cues"), "{supplied:?}");
    assert!(
        !supplied.contains(&"voice.wake"),
        "the file sets wake: the profile does not supply it"
    );
    let cues = f.entry("voice.state_cues").unwrap();
    assert_eq!(
        (cues.value, cues.source),
        (Value::Bool(true), Source::Profile)
    );
    let wake = f.entry("voice.wake").unwrap();
    assert_eq!(
        (wake.value, wake.source),
        (Value::Bool(false), Source::File)
    );
    assert!(f.is_dirty());
}

#[test]
fn saving_the_profile_writes_its_line_and_needs_a_restart() {
    let (_dir, path) = config_file(Some("[voice]\nsilence_ms = 1200\n"));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.set_profile(Some(Profile::EyesFree));
    assert!(matches!(
        f.save(&path, &keys, now()),
        Outcome::Saved { restart: true, .. }
    ));
    let c = parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(c.profile, Some(Profile::EyesFree));
    assert_eq!(c.voice.silence_ms, 1200);
    assert!(!f.profile().dirty);
}

#[test]
fn leaving_the_profile_shows_the_defaults_again() {
    let keys = MockKeys::default();
    let mut f = Form::new(Some("profile = \"eyes_free\"\n"), &keys).unwrap();
    assert_eq!(f.entry("ui.scale").unwrap().source, Source::Profile);
    f.set_profile(None);
    let scale = f.entry("ui.scale").unwrap();
    assert_eq!(
        (scale.value, scale.source),
        (Value::Decimal(1.0), Source::Default)
    );
    f.revert();
    assert_eq!(f.profile().profile, Some(Profile::EyesFree));
}

#[test]
fn an_entry_set_to_the_profiles_value_is_not_dirty_against_it() {
    let keys = MockKeys::default();
    let mut f = Form::new(Some("profile = \"eyes_free\"\n"), &keys).unwrap();
    f.edit("voice.wake", Input::Switch(true));
    assert!(!f.is_dirty(), "the profile already gives it");
    f.edit("voice.wake", Input::Switch(false));
    assert!(f.is_dirty());
}
