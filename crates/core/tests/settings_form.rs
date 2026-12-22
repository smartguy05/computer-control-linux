//! The settings form both windows render: what is shown, editing and
//! validation, what is dirty, Revert and "back to default", and Save.

mod settings_common;

use cc_core::config::{Config, parse};
use cc_core::settings::form::Outcome;
use cc_core::settings::{DeviceKind, Form, Input, Level, Section, Source, Value, entries, entry};
use settings_common::{MockKeys, config_file, now};

const FILE: &str = "# mine\n[voice]\nsilence_ms = 1200\n\n[control]\nallow_actions = true\n";

fn form(text: Option<&str>) -> Form {
    Form::new(text, &MockKeys::default()).unwrap()
}

fn shown_keys(f: &Form) -> Vec<&'static str> {
    f.sections()
        .iter()
        .flat_map(|s| s.entries.iter().map(|e| e.entry.key))
        .collect()
}

#[test]
fn basic_entries_first_and_advanced_ones_on_request() {
    let mut f = form(None);
    let sections = f.sections();
    let order: Vec<Section> = sections.iter().map(|s| s.section).collect();
    let expected: Vec<Section> = Section::ALL
        .into_iter()
        .filter(|s| order.contains(s))
        .collect();
    assert_eq!(order, expected, "the window's order");
    assert!(
        sections
            .iter()
            .all(|s| !s.entries.is_empty() && !s.title.is_empty())
    );
    for e in sections.iter().flat_map(|s| &s.entries) {
        assert_eq!(e.entry.level, Level::Basic, "{}", e.entry.key);
    }
    assert!(!shown_keys(&f).contains(&"control.jpeg_quality"));
    f.set_advanced(true);
    let all = shown_keys(&f);
    assert!(all.contains(&"control.jpeg_quality"));
    assert_eq!(all.len(), entries().len(), "everything with Advanced on");
}

#[test]
fn search_shows_only_the_matches() {
    let mut f = form(None);
    f.set_advanced(true);
    f.set_search("PAUSE");
    let found = shown_keys(&f);
    assert!(found.contains(&"voice.silence_ms"), "{found:?}");
    assert!(!found.contains(&"control.allow_actions"), "{found:?}");
    f.set_search("  ");
    assert_eq!(shown_keys(&f).len(), entries().len());
    f.set_search("zzzz no such words");
    assert!(f.sections().is_empty());
}

#[test]
fn each_entry_shows_its_value_source_and_accessible_text() {
    let f = form(Some(FILE));
    let silence = f.entry("voice.silence_ms").unwrap();
    assert_eq!(silence.value, Value::Whole(1200));
    assert_eq!(silence.text, "1200");
    assert_eq!(silence.source, Source::File);
    assert!(!silence.dirty && silence.problem.is_none());
    assert_eq!(f.entry("voice.wake").unwrap().source, Source::Default);
    for e in entries() {
        let v = f.entry(e.key).unwrap();
        assert_eq!(v.accessible_name, e.label, "{}", e.key);
        assert!(v.description.contains(e.help), "{}", e.key);
        if let Some(note) = e.safety {
            assert!(
                v.description.contains(note),
                "{}: the note is read out",
                e.key
            );
        }
    }
    assert!(f.entry("no.such").is_none());
}

#[test]
fn an_edit_is_pending_until_saved_and_undoing_it_clears_it() {
    let mut f = form(Some(FILE));
    assert!(!f.is_dirty());
    f.edit("voice.wake", Input::Switch(true));
    f.edit("voice.silence_ms", Input::Text("1500".into()));
    let wake = f.entry("voice.wake").unwrap();
    assert!(wake.dirty && wake.value == Value::Bool(true));
    let mut dirty = f.dirty_keys();
    dirty.sort();
    assert_eq!(dirty, ["voice.silence_ms", "voice.wake"]);
    f.edit("voice.silence_ms", Input::Text("1200".into()));
    assert!(
        !f.entry("voice.silence_ms").unwrap().dirty,
        "back to the file's value"
    );
    f.revert_entry("voice.wake");
    assert!(!f.is_dirty());
    f.edit("voice.wake", Input::Switch(true));
    f.revert();
    assert!(!f.is_dirty());
    assert_eq!(f.entry("voice.wake").unwrap().value, Value::Bool(false));
}

#[test]
fn typed_text_that_does_not_fit_is_kept_with_a_plain_problem() {
    let mut f = form(Some(FILE));
    f.edit("voice.silence_ms", Input::Text("about a second".into()));
    let v = f.entry("voice.silence_ms").unwrap();
    assert_eq!(v.text, "about a second", "what was typed stays in the box");
    assert_eq!(v.value, Value::Whole(1200), "the value does not change");
    let why = v.problem.expect("a problem is shown");
    assert!(
        !why.contains("ParseIntError") && !why.contains("invalid"),
        "{why}"
    );
    f.edit("voice.speech_rate", Input::Text("9".into()));
    let rate = f.entry("voice.speech_rate").unwrap();
    assert!(rate.problem.unwrap().contains("2"), "says the range");
    f.edit("voice.silence_ms", Input::Text("1300".into()));
    assert!(
        f.entry("voice.silence_ms").unwrap().problem.is_none(),
        "fixed"
    );
}

#[test]
fn choices_are_shown_with_labels_and_picked_by_index() {
    let mut f = form(None);
    let confirm = f.entry("control.confirm").unwrap();
    assert_eq!(confirm.choices.len(), 3);
    assert!(confirm.choices.iter().all(|c| !c.label.is_empty()));
    let selected: Vec<_> = confirm.choices.iter().filter(|c| c.selected).collect();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].value, Value::Text("every".into()));
    f.edit("control.confirm", Input::Choice(1));
    assert_eq!(
        f.entry("control.confirm").unwrap().value,
        Value::Text("risky".into())
    );
    f.edit("control.confirm", Input::Choice(99));
    assert_eq!(
        f.entry("control.confirm").unwrap().value,
        Value::Text("risky".into()),
        "an index out of range changes nothing"
    );
}

#[test]
fn devices_come_from_the_platform_and_a_missing_one_is_not_lost() {
    let mut f = form(Some("[voice]\ninput_device = \"Old headset\"\n"));
    f.set_devices(
        DeviceKind::Microphone,
        vec!["USB microphone".into(), "Webcam".into()],
    );
    let mic = f.entry("voice.input_device").unwrap();
    let labels: Vec<&str> = mic.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        mic.choices[0].value,
        Value::Text(String::new()),
        "system default first"
    );
    assert!(labels.contains(&"USB microphone") && labels.contains(&"Webcam"));
    let old = mic
        .choices
        .iter()
        .find(|c| c.value == Value::Text("Old headset".into()))
        .expect("the configured device stays a choice");
    assert!(old.selected);
    let webcam = labels.iter().position(|l| *l == "Webcam").unwrap();
    f.edit("voice.input_device", Input::Choice(webcam));
    assert_eq!(
        f.entry("voice.input_device").unwrap().value,
        Value::Text("Webcam".into())
    );
    assert!(
        f.entry("voice.output_device").unwrap().choices.len() == 1,
        "no speakers given"
    );
}

#[test]
fn lists_are_edited_as_items() {
    let mut f = form(None);
    f.edit(
        "privacy.sensitive_apps",
        Input::List(vec![" org.signal.Signal ".into(), "".into()]),
    );
    let v = f.entry("privacy.sensitive_apps").unwrap();
    assert_eq!(
        v.value,
        Value::List(vec!["org.signal.Signal".into()]),
        "trimmed, blanks dropped"
    );
    assert_eq!(v.text, "org.signal.Signal");
}

#[test]
fn back_to_default_shows_what_will_apply_and_removes_the_line_on_save() {
    let (_dir, path) = config_file(Some(FILE));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.to_default("voice.silence_ms");
    let v = f.entry("voice.silence_ms").unwrap();
    assert!(v.dirty);
    assert_eq!(v.source, Source::Default);
    assert_eq!(
        v.value,
        Value::Whole(Config::default().voice.silence_ms.into())
    );
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        !text.contains("silence_ms") && text.contains("# mine"),
        "{text}"
    );
}

#[test]
fn save_writes_keeps_a_backup_and_says_a_restart_is_needed() {
    let (dir, path) = config_file(Some(FILE));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.edit("control.allow_actions", Input::Switch(false));
    f.edit("voice.silence_ms", Input::Text("1500".into()));
    match f.save(&path, &keys, now()) {
        Outcome::Saved {
            restart,
            backup,
            unsaved_keys,
        } => {
            assert!(restart, "actions are read when the session starts");
            let backup = backup.expect("the old file is kept");
            assert!(backup.starts_with(dir.path()));
            assert_eq!(std::fs::read_to_string(backup).unwrap(), FILE);
            assert!(unsaved_keys.is_empty());
        }
        other => panic!("saved, not {other:?}"),
    }
    let c = parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!((c.voice.silence_ms, c.control.allow_actions), (1500, false));
    assert!(!f.is_dirty(), "the form now shows the saved file");
    assert_eq!(
        f.entry("voice.silence_ms").unwrap().value,
        Value::Whole(1500)
    );
    assert_eq!(f.save(&path, &keys, now()), Outcome::Nothing);
    assert!(!Outcome::Nothing.message().is_empty());
}

#[test]
fn a_save_with_a_problem_is_refused_and_keeps_the_edits() {
    let (_dir, path) = config_file(Some(FILE));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.edit("voice.wake", Input::Switch(true));
    f.edit("voice.silence_ms", Input::Text("soon".into()));
    let Outcome::Refused(why) = f.save(&path, &keys, now()) else {
        panic!("refused");
    };
    assert!(
        why.contains(entry("voice.silence_ms").unwrap().label),
        "{why}"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        FILE,
        "nothing written"
    );
    assert!(f.is_dirty(), "the edits are still there to fix");
}

#[test]
fn a_file_changed_meanwhile_is_not_overwritten() {
    let (_dir, path) = config_file(Some(FILE));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.edit("voice.wake", Input::Switch(true));
    std::fs::write(&path, "[voice]\nsilence_ms = 700\n").unwrap();
    let outcome = f.save(&path, &keys, now());
    assert!(matches!(outcome, Outcome::Refused(_)), "{outcome:?}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[voice]\nsilence_ms = 700\n"
    );
}

#[test]
fn a_file_with_a_bad_line_opens_with_that_entry_marked() {
    let f = form(Some("[voice]\nsilence_ms = \"slow\"\nwake = true\n"));
    assert!(f.entry("voice.silence_ms").unwrap().problem.is_some());
    assert_eq!(f.entry("voice.wake").unwrap().value, Value::Bool(true));
    assert!(Form::new(Some("[voice\n"), &MockKeys::default()).is_err());
}

#[test]
fn each_entry_says_where_its_value_comes_from_in_words() {
    let mut f = form(Some(FILE));
    let silence = f.entry("voice.silence_ms").unwrap();
    assert_eq!(silence.state(), "Set in the settings file");
    assert!(silence.can_reset());
    let wake = f.entry("voice.wake").unwrap();
    assert_eq!(wake.state(), "Built-in default");
    assert!(!wake.can_reset(), "nothing to reset");
    f.edit("voice.wake", Input::Switch(true));
    let wake = f.entry("voice.wake").unwrap();
    assert_eq!(wake.state(), "Changed, not saved yet");
    assert!(wake.can_reset());
}
