//! The config file's text after the window's edits: comments, order and
//! unknown keys kept, only what differs from the profile or default written,
//! every result checked before it is returned.

use cc_core::config::{Config, ConfirmPolicy, Profile, parse};
use cc_core::settings::edit::apply;
use cc_core::settings::{Edit, Value, entry};

const FILE: &str = "\
# My settings, by hand
[voice]
# how long a pause ends a command
silence_ms = 1200
mystery = \"kept\"   # a key cclinux does not know

[control]
allow_actions = false
";

fn cfg(text: &str) -> Config {
    parse(text).unwrap_or_else(|e| panic!("{text}\n{e}"))
}

#[test]
fn a_changed_line_keeps_its_comment_and_everything_else_stays() {
    let text = apply(
        Some(FILE),
        &[Edit::set("voice.silence_ms", Value::Whole(1500))],
    )
    .unwrap();
    assert!(text.contains("# My settings, by hand\n"), "{text}");
    assert!(
        text.contains("# how long a pause ends a command\nsilence_ms = 1500\n"),
        "{text}"
    );
    assert!(
        text.contains("mystery = \"kept\"   # a key cclinux does not know"),
        "{text}"
    );
    assert!(text.find("[voice]") < text.find("[control]"), "order kept");
    assert_eq!(cfg(&text).voice.silence_ms, 1500);
}

#[test]
fn a_new_key_goes_into_its_table_which_is_made_when_missing() {
    let text = apply(
        Some(FILE),
        &[
            Edit::set("voice.wake", Value::Bool(true)),
            Edit::set("memory.learn", Value::Bool(true)),
        ],
    )
    .unwrap();
    let c = cfg(&text);
    assert!(c.voice.wake && c.memory.learn);
    assert_eq!(text.matches("[voice]").count(), 1, "{text}");
    assert!(text.contains("[memory]"), "{text}");
    let fresh = apply(None, &[Edit::set("voice.wake", Value::Bool(true))]).unwrap();
    assert!(cfg(&fresh).voice.wake);
    assert!(!fresh.contains("[control]"), "only what was set: {fresh}");
}

#[test]
fn a_value_equal_to_what_applies_without_the_line_is_not_written() {
    let same = apply(
        Some(FILE),
        &[Edit::set("voice.speech_rate", Value::Decimal(1.0))],
    )
    .unwrap();
    assert_eq!(same, FILE, "the default needs no line");
    let back = apply(
        Some(FILE),
        &[Edit::set("voice.silence_ms", Value::Whole(900))],
    )
    .unwrap();
    assert!(
        !back.contains("silence_ms"),
        "the default's line goes: {back}"
    );
    assert!(back.contains("mystery"), "{back}");
    let profile = "profile = \"eyes_free\"\n\n[voice]\nwake = false\n";
    let on = apply(Some(profile), &[Edit::set("voice.wake", Value::Bool(true))]).unwrap();
    assert!(!on.contains("wake ="), "the profile gives it: {on}");
    assert!(cfg(&on).voice.wake);
    let off = apply(
        Some("profile = \"eyes_free\"\n"),
        &[Edit::set("voice.wake", Value::Bool(false))],
    )
    .unwrap();
    assert!(!cfg(&off).voice.wake, "differs from the profile: written");
}

#[test]
fn what_applies_without_the_line_reads_the_rest_of_the_file() {
    // `confirm_each_step = false` means "never" while `confirm` is unset.
    let legacy = "[control]\nconfirm_each_step = false\n";
    let text = apply(
        Some(legacy),
        &[Edit::set("control.confirm", Value::Text("every".into()))],
    )
    .unwrap();
    assert_eq!(cfg(&text).control.confirm_policy(), ConfirmPolicy::Every);
}

#[test]
fn remove_goes_back_to_the_profile_or_default() {
    let text = apply(Some(FILE), &[Edit::remove("voice.silence_ms")]).unwrap();
    assert!(!text.contains("silence_ms"), "{text}");
    assert!(
        text.contains("mystery") && text.contains("allow_actions"),
        "{text}"
    );
    assert_eq!(
        cfg(&text).voice.silence_ms,
        Config::default().voice.silence_ms
    );
    let none = apply(Some(FILE), &[Edit::remove("voice.wake")]).unwrap();
    assert_eq!(none, FILE, "removing an unset key changes nothing");
}

#[test]
fn the_profile_line_goes_first_and_touches_nothing_else() {
    let on = apply(Some(FILE), &[Edit::Profile(Some(Profile::EyesFree))]).unwrap();
    let first = on
        .lines()
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .unwrap();
    assert_eq!(first, "profile = \"eyes_free\"", "{on}");
    let c = cfg(&on);
    assert_eq!(c.profile, Some(Profile::EyesFree));
    assert!(!c.control.allow_actions, "the file's own line still wins");
    assert!(
        on.contains("silence_ms = 1200") && on.contains("mystery"),
        "{on}"
    );
    let off = apply(Some(&on), &[Edit::Profile(None)]).unwrap();
    assert!(!off.contains("profile"), "{off}");
    assert_eq!(cfg(&off), cfg(FILE));
}

#[test]
fn lists_are_written_as_lists_and_an_empty_one_is_the_default() {
    let text = apply(
        Some(FILE),
        &[Edit::set(
            "privacy.sensitive_apps",
            Value::List(vec![
                "org.signal.Signal".into(),
                "org.gnome.Evolution".into(),
            ]),
        )],
    )
    .unwrap();
    assert_eq!(
        cfg(&text).privacy.sensitive_apps,
        ["org.signal.Signal", "org.gnome.Evolution"]
    );
    let empty = apply(
        Some(&text),
        &[Edit::set("privacy.sensitive_apps", Value::List(vec![]))],
    )
    .unwrap();
    assert!(!empty.contains("sensitive_apps"), "{empty}");
}

#[test]
fn a_bad_edit_is_refused_in_plain_words() {
    let label = entry("voice.speech_rate").unwrap().label;
    let err = apply(
        Some(FILE),
        &[Edit::set("voice.speech_rate", Value::Decimal(9.0))],
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains(label), "names the setting: {err}");
    let err = apply(
        Some(FILE),
        &[Edit::set("voice.silence_ms", Value::Text("slow".into()))],
    )
    .unwrap_err()
    .to_string();
    assert!(!err.contains("invalid type"), "{err}");
    assert!(
        apply(
            Some(FILE),
            &[Edit::set("voice.no_such_key", Value::Bool(true))]
        )
        .is_err()
    );
    assert!(
        apply(
            Some(FILE),
            &[Edit::set(
                "control.confirm",
                Value::Text("sometimes".into())
            )]
        )
        .is_err()
    );
}

#[test]
fn a_file_that_is_not_toml_is_refused_as_it_is() {
    let broken = "[voice\nwake = true\n";
    let err = apply(Some(broken), &[Edit::set("voice.wake", Value::Bool(false))]).unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn the_same_edits_over_their_own_result_change_nothing() {
    let edits = [
        Edit::Profile(Some(Profile::EyesFree)),
        Edit::set("voice.silence_ms", Value::Whole(1500)),
        Edit::set("ui.big_key", Value::Text("F13".into())),
        Edit::set("voice.turn_check", Value::Bool(true)),
    ];
    let once = apply(Some(FILE), &edits).unwrap();
    assert_eq!(apply(Some(&once), &edits).unwrap(), once);
    assert_eq!(
        apply(Some(FILE), &[]).unwrap(),
        FILE,
        "no edits: the same bytes"
    );
}

#[test]
fn choices_written_as_words_or_switches_parse_back() {
    let text = apply(
        None,
        &[
            Edit::set("voice.turn_check", Value::Text("if_key".into())),
            Edit::set("control.approve_by", Value::Text("both".into())),
            Edit::set("model.effort", Value::Text("low".into())),
        ],
    )
    .unwrap();
    let c = cfg(&text);
    assert_eq!(c.voice.turn_check, cc_core::config::TurnCheck::IfKey);
    assert_eq!(c.control.approve_by, cc_core::config::ApproveBy::Both);
    assert_eq!(c.model.effort, cc_core::config::Effort::Low);
}
