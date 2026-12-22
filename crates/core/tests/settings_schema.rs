//! The settings description: every config key is either in the window or
//! left out with a reason, every entry is plain words, the right kind, and
//! carries a safety note where it weakens a protection.

use cc_core::config::{Config, ConfirmPolicy, Profile, ProviderKind, parse};
use cc_core::settings::{
    Applies, DeviceKind, Entry, KEYS, Kind, Level, Literal, NOT_SHOWN, Section, Value, entries,
    entry,
};
use std::collections::BTreeSet;

/// Every dotted key the config can hold, Options set so none is skipped.
fn config_keys() -> BTreeSet<String> {
    let mut c = Config {
        profile: Some(Profile::EyesFree),
        ..Config::default()
    };
    c.control.confirm = Some(ConfirmPolicy::Risky);
    let table = toml::Table::try_from(c).unwrap();
    let mut out = BTreeSet::new();
    collect(&table, "", &mut out);
    out
}

fn collect(table: &toml::Table, path: &str, out: &mut BTreeSet<String>) {
    for (key, value) in table {
        let here = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        match value {
            toml::Value::Table(t) => collect(t, &here, out),
            _ => {
                out.insert(here);
            }
        }
    }
}

/// The entries, which must exist for the checks below to mean anything.
fn all() -> &'static [Entry] {
    let all = entries();
    assert!(
        all.len() > 40,
        "every user-facing key is described: {}",
        all.len()
    );
    all
}

fn must(key: &str) -> &'static Entry {
    entry(key).unwrap_or_else(|| panic!("{key} is in the settings window"))
}

#[test]
fn every_config_key_is_described_or_left_out_with_a_reason() {
    let described: BTreeSet<&str> = entries().iter().map(|e| e.key).collect();
    let left_out: BTreeSet<&str> = NOT_SHOWN.iter().map(|n| n.key).collect();
    for key in config_keys() {
        let (d, l) = (
            described.contains(key.as_str()),
            left_out.contains(key.as_str()),
        );
        assert!(
            d || l,
            "{key} is neither in the settings window nor on NOT_SHOWN: describe it in \
             settings/schema/entries.rs or say there why it is left out"
        );
        assert!(!(d && l), "{key} is both described and left out");
    }
    assert!(!entries().is_empty());
}

#[test]
fn every_entry_and_left_out_key_is_a_real_key_once() {
    let keys = config_keys();
    let mut seen = BTreeSet::new();
    for e in all() {
        assert!(keys.contains(e.key), "{} is not a config key", e.key);
        assert!(seen.insert(e.key), "{} is described twice", e.key);
    }
    for n in NOT_SHOWN {
        assert!(keys.contains(n.key), "{} is not a config key", n.key);
        assert!(seen.insert(n.key), "{} is listed twice", n.key);
        assert!(n.reason.trim().len() > 10, "{} needs a reason", n.key);
    }
}

#[test]
fn the_profile_and_the_legacy_switch_are_left_out_on_purpose() {
    for key in ["profile", "control.confirm_each_step"] {
        assert!(
            NOT_SHOWN.iter().any(|n| n.key == key),
            "{key}: the profile has its own switch, the legacy key is `confirm`'s"
        );
    }
}

/// Words a helper should not have to know.
const JARGON: [&str; 9] = [
    "toml", "boolean", "stt", "tts", "ms", "json", "regex", "true", "false",
];

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[test]
fn labels_and_help_are_plain_words() {
    for e in entries() {
        let label = e.label.trim();
        assert!(!label.is_empty() && label.len() <= 48, "{}: label", e.key);
        assert!(label.chars().next().unwrap().is_uppercase(), "{}", e.key);
        assert!(
            !label.contains('_') && !e.help.contains('_'),
            "{}: no key names",
            e.key
        );
        assert!(
            e.help.trim().ends_with('.'),
            "{}: help is a sentence",
            e.key
        );
        assert!(e.help.len() <= 200, "{}: one sentence of help", e.key);
        for w in words(label).iter().chain(words(e.help).iter()) {
            assert!(!JARGON.contains(&w.as_str()), "{}: jargon {w:?}", e.key);
        }
    }
    for s in Section::ALL {
        assert!(!s.title().is_empty() && s.title() != s.table(), "{s:?}");
        assert!(
            entries().iter().any(|e| e.section() == s),
            "{s:?} has no entries"
        );
    }
}

#[test]
fn keys_that_weaken_a_protection_say_so_beside_them() {
    for key in [
        "control.allow_actions",
        "control.confirm",
        "control.approve_by",
        "privacy.sensitive_apps",
        "memory.learn",
        "report.enabled",
        "voice.stt",
        "voice.tts",
    ] {
        let note = must(key)
            .safety
            .unwrap_or_else(|| panic!("{key} needs a safety note"));
        assert!(note.trim().ends_with('.') && note.len() <= 240, "{key}");
    }
    for key in ["voice.stt", "voice.tts"] {
        assert!(
            must(key).safety.unwrap().contains("OpenAI"),
            "{key}: say that speech or text goes to OpenAI"
        );
    }
    for e in entries().iter().filter(|e| e.safety.is_some()) {
        assert_eq!(
            e.level,
            Level::Basic,
            "{}: a safety switch is never hidden",
            e.key
        );
    }
}

#[test]
fn each_key_has_the_right_kind() {
    assert_eq!(must("control.allow_actions").kind, Kind::Switch);
    assert_eq!(must("memory.learn").kind, Kind::Switch);
    assert_eq!(must("privacy.sensitive_apps").kind, Kind::List);
    assert_eq!(
        must("voice.input_device").kind,
        Kind::Device(DeviceKind::Microphone)
    );
    assert_eq!(
        must("voice.output_device").kind,
        Kind::Device(DeviceKind::Speaker)
    );
    for key in ["ui.hotkey", "ui.stop_hotkey", "ui.big_key"] {
        assert_eq!(must(key).kind, Kind::Chord, "{key}");
    }
    for key in [
        "voice.whisper_model",
        "voice.whisper_bin",
        "voice.piper_voice",
    ] {
        assert_eq!(must(key).kind, Kind::Path, "{key}");
    }
    assert!(matches!(must("voice.silence_ms").kind, Kind::Whole { .. }));
    match must("voice.speech_rate").kind {
        Kind::Decimal { min, max, .. } => assert_eq!((min, max), (0.5, 2.0)),
        other => panic!("speech_rate is a decimal, not {other:?}"),
    }
    let options = |key: &str| match must(key).kind {
        Kind::Choice(c) => c.iter().map(|c| c.value).collect::<Vec<_>>(),
        other => panic!("{key} is a choice, not {other:?}"),
    };
    use Literal::{Bool, Word};
    assert_eq!(
        options("control.confirm"),
        [Word("every"), Word("risky"), Word("never")]
    );
    assert_eq!(
        options("control.approve_by"),
        [Word("card"), Word("voice"), Word("both")]
    );
    assert_eq!(options("voice.stt"), [Word("whisper"), Word("openai")]);
    assert_eq!(
        options("voice.turn_check"),
        [Bool(false), Bool(true), Word("if_key")]
    );
    let providers = options("model.provider");
    for p in [
        ProviderKind::Demo,
        ProviderKind::Anthropic,
        ProviderKind::OpenAi,
        ProviderKind::Gemini,
    ] {
        let word = toml::Value::try_from(p).unwrap();
        let word = word.as_str().unwrap();
        assert!(
            providers.iter().any(|o| matches!(o, Word(w) if *w == word)),
            "{p:?} is offered"
        );
    }
}

/// `literal` as the file writes it.
fn spelled(literal: Literal) -> String {
    match literal {
        Literal::Word(w) => format!("{w:?}"),
        Literal::Bool(b) => b.to_string(),
    }
}

#[test]
fn every_choice_is_a_value_the_config_takes() {
    for e in all() {
        let Kind::Choice(choices) = e.kind else {
            continue;
        };
        assert!(choices.len() >= 2, "{}", e.key);
        let mut configs = Vec::new();
        for c in choices {
            assert!(!c.label.trim().is_empty(), "{}: option label", e.key);
            let text = format!("[{}]\n{} = {}\n", e.table(), e.name(), spelled(c.value));
            let cfg = parse(&text).unwrap_or_else(|err| panic!("{text}: {err}"));
            assert!(
                !configs.contains(&cfg),
                "{}: two options mean the same",
                e.key
            );
            configs.push(cfg);
            assert!(
                e.check(&c.value.value()).is_ok(),
                "{}: {:?}",
                e.key,
                c.value
            );
        }
        assert!(
            e.check(&Value::Text("no such option".into())).is_err(),
            "{}",
            e.key
        );
    }
}

#[test]
fn numbers_have_ranges_that_hold_their_defaults() {
    let defaults = toml::Table::try_from(Config::default()).unwrap();
    for e in all() {
        let default = defaults
            .get(e.table())
            .and_then(|t| t.get(e.name()))
            .cloned();
        match e.kind {
            Kind::Whole { min, max, step, .. } => {
                assert!(min < max && step > 0, "{}", e.key);
                let d = default.and_then(|v| v.as_integer()).expect(e.key);
                assert!((min..=max).contains(&d), "{}: default {d}", e.key);
                assert!(e.check(&Value::Whole(max + 1)).is_err(), "{}", e.key);
                assert!(e.check(&Value::Whole(min - 1)).is_err(), "{}", e.key);
            }
            Kind::Decimal { min, max, step, .. } => {
                assert!(min < max && step > 0.0, "{}", e.key);
                let d = default.and_then(|v| v.as_float()).expect(e.key);
                assert!(d >= min && d <= max, "{}: default {d}", e.key);
                assert!(e.check(&Value::Decimal(max + step)).is_err(), "{}", e.key);
            }
            _ => {}
        }
    }
}

#[test]
fn a_bad_value_is_refused_in_plain_words_naming_the_setting() {
    let e = must("voice.speech_rate");
    let why = e.check(&Value::Decimal(9.0)).unwrap_err();
    assert!(why.contains(e.label), "{why}");
    assert!(
        why.contains("0.5") && why.contains('2'),
        "{why}: says the range"
    );
    let why = must("voice.silence_ms")
        .check(&Value::Text("slow".into()))
        .unwrap_err();
    assert!(
        !why.contains("invalid type") && !why.contains("Value"),
        "{why}"
    );
    assert!(
        must("control.allow_actions")
            .check(&Value::Bool(true))
            .is_ok()
    );
    assert!(
        must("control.allow_actions")
            .check(&Value::Whole(1))
            .is_err()
    );
}

#[test]
fn the_everyday_settings_are_basic_and_the_technical_ones_advanced() {
    for key in [
        "control.screen_context",
        "control.allow_actions",
        "control.confirm",
        "control.approve_by",
        "voice.wake",
        "voice.speech_rate",
        "voice.input_device",
        "voice.output_device",
        "voice.silence_ms",
        "ui.scale",
        "privacy.sensitive_apps",
        "model.provider",
    ] {
        assert_eq!(must(key).level, Level::Basic, "{key}");
    }
    for key in [
        "control.jpeg_quality",
        "control.screenshot_max_side",
        "model.max_tokens",
        "model.endpoint",
        "voice.whisper_bin",
    ] {
        assert_eq!(must(key).level, Level::Advanced, "{key}");
    }
}

#[test]
fn what_the_session_was_built_with_needs_a_restart() {
    for key in [
        "model.provider",
        "voice.mode",
        "voice.input_device",
        "ui.hotkey",
        "control.allow_actions",
    ] {
        assert_eq!(must(key).applies, Applies::Restart, "{key}");
    }
}

#[test]
fn units_are_said_in_words() {
    for e in entries() {
        if let Kind::Whole { unit, .. } | Kind::Decimal { unit, .. } = e.kind {
            let label = unit.label();
            assert!(
                !words(label).iter().any(|w| w == "ms"),
                "{}: {label}",
                e.key
            );
        }
    }
    assert!(matches!(
        must("voice.silence_ms").kind,
        Kind::Whole { unit, .. } if !unit.label().is_empty()
    ));
}

#[test]
fn the_keys_offered_are_the_providers_and_the_reports_token() {
    let names: Vec<&str> = KEYS.iter().map(|k| k.name).collect();
    for p in [
        ProviderKind::Anthropic,
        ProviderKind::OpenAi,
        ProviderKind::Gemini,
    ] {
        assert!(names.contains(&p.key_name()), "{p:?}");
    }
    assert!(names.contains(&"github"));
    assert!(!names.contains(&"demo"), "the demo has no key");
    for k in KEYS {
        assert!(!k.label.is_empty() && k.help.ends_with('.'), "{}", k.name);
    }
}
