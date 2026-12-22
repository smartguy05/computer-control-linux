//! The form over awkward files: a line the config does not take can be put
//! back to its default, the legacy approval line goes with "back to
//! default", and a message names only buttons the window has.

mod settings_common;

use cc_core::config::{Config, ConfirmPolicy, parse};
use cc_core::settings::form::{Outcome, UNDO_ALL};
use cc_core::settings::{Form, Input, Secret, Source, Value};
use settings_common::{MockKeys, config_file, now};

const BAD: &str = "[voice]\nsilence_ms = \"slow\"\nwake = true\n";

#[test]
fn a_bad_line_counts_as_the_files_and_can_be_reset() {
    let f = Form::new(Some(BAD), &MockKeys::default()).unwrap();
    let v = f.entry("voice.silence_ms").unwrap();
    assert!(v.problem.is_some());
    assert_eq!(v.source, Source::File, "the file has a line for it");
    assert!(v.can_reset(), "back to default removes the bad line");
}

#[test]
fn back_to_default_over_a_bad_line_saves_a_file_that_parses() {
    let (_dir, path) = config_file(Some(BAD));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.to_default("voice.silence_ms");
    assert!(f.is_dirty(), "the bad line goes on Save");
    assert!(f.entry("voice.silence_ms").unwrap().problem.is_none());
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    let text = std::fs::read_to_string(&path).unwrap();
    let c = parse(&text).unwrap_or_else(|e| panic!("{text}\n{e}"));
    assert_eq!(c.voice.silence_ms, Config::default().voice.silence_ms);
    assert!(c.voice.wake, "the rest stays");
}

#[test]
fn typing_the_default_over_a_bad_line_saves_too() {
    let (_dir, path) = config_file(Some(BAD));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    let default = Config::default().voice.silence_ms.to_string();
    f.edit("voice.silence_ms", Input::Text(default));
    assert!(f.is_dirty());
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    assert!(parse(&std::fs::read_to_string(&path).unwrap()).is_ok());
}

#[test]
fn a_bad_switch_line_can_be_set_to_its_default() {
    let text = "[voice]\nwake = \"yes\"\n";
    let (_dir, path) = config_file(Some(text));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.edit("voice.wake", Input::Switch(Config::default().voice.wake));
    assert!(f.is_dirty());
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    assert!(parse(&std::fs::read_to_string(&path).unwrap()).is_ok());
}

fn back_to_default_restores_approvals(text: &str) {
    let (_dir, path) = config_file(Some(text));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    assert_eq!(
        f.entry("control.confirm").unwrap().value,
        Value::Text("never".into())
    );
    f.to_default("control.confirm");
    assert!(f.is_dirty(), "{text}");
    let v = f.entry("control.confirm").unwrap();
    assert_ne!(v.source, Source::File, "{text}");
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("confirm"), "{saved}");
    assert_eq!(
        parse(&saved).unwrap().control.confirm_policy(),
        Config::default().control.confirm_policy()
    );
}

#[test]
fn back_to_default_removes_the_legacy_approval_line() {
    back_to_default_restores_approvals("[control]\nconfirm_each_step = false\n");
}

#[test]
fn back_to_default_removes_both_approval_lines() {
    back_to_default_restores_approvals(
        "[control]\nconfirm = \"never\"\nconfirm_each_step = false\n",
    );
}

#[test]
fn setting_the_approval_drops_the_legacy_line() {
    let (_dir, path) = config_file(Some("[control]\nconfirm_each_step = false\n"));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.edit("control.confirm", Input::Text("every".into()));
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("confirm_each_step"), "{saved}");
    assert_eq!(
        parse(&saved).unwrap().control.confirm_policy(),
        ConfirmPolicy::Every
    );
}

#[test]
fn an_empty_key_names_the_windows_own_undo_button() {
    let (_dir, path) = config_file(None);
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.replace_key("anthropic", Secret::new("  "));
    let Outcome::Refused(why) = f.save(&path, &keys, now()) else {
        panic!("an empty key is refused");
    };
    assert!(why.contains(UNDO_ALL), "{why}");
    assert!(!why.contains("Revert"), "{why}");
}
