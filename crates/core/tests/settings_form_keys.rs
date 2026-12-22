//! Keys in the settings form: never read, only "stored" or "not stored",
//! replaced or removed through [`Keys`]; a key never reaches the form's text,
//! a message or the file.

mod settings_common;

use cc_core::settings::form::{KeyPending, Outcome};
use cc_core::settings::{Form, Input, KEYS, Secret};
use settings_common::{KeyCall, MockKeys, config_file, now};

const KEY: &str = "sk-test-not-a-real-key-1234567890";

#[test]
fn keys_are_listed_as_stored_or_not_never_by_value() {
    let keys = MockKeys::with(&["openai"]);
    let f = Form::new(None, &keys).unwrap();
    let views = f.keys();
    assert_eq!(views.len(), KEYS.len());
    let openai = views.iter().find(|k| k.name == "openai").unwrap();
    assert!(openai.stored && openai.state == "Stored");
    let github = views.iter().find(|k| k.name == "github").unwrap();
    assert!(!github.stored && github.state == "Not stored");
    assert!(views.iter().all(|k| k.pending.is_none()));
}

#[test]
fn a_replaced_key_goes_to_the_keyring_and_nowhere_else() {
    let (_dir, path) = config_file(Some("[voice]\nwake = false\n"));
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.replace_key("openai", Secret::new(KEY));
    f.edit("voice.wake", Input::Switch(true));
    let pending = f.keys().into_iter().find(|k| k.name == "openai").unwrap();
    assert_eq!(pending.pending, Some(KeyPending::Replace));
    assert!(f.is_dirty());
    assert!(!format!("{f:?}").contains(KEY), "the form's Debug hides it");
    assert!(!format!("{:?}", f.keys()).contains(KEY));
    let outcome = f.save(&path, &keys, now());
    assert!(
        matches!(outcome, Outcome::Saved { restart: true, .. }),
        "{outcome:?}"
    );
    assert!(!format!("{outcome:?}").contains(KEY) && !outcome.message().contains(KEY));
    assert_eq!(
        keys.calls(),
        [KeyCall::Replace("openai".into(), KEY.into())]
    );
    assert!(!std::fs::read_to_string(&path).unwrap().contains(KEY));
    assert!(f.keys().iter().any(|k| k.name == "openai" && k.stored));
    assert!(!f.is_dirty());
}

#[test]
fn a_removed_key_is_removed_through_the_store() {
    let (_dir, path) = config_file(None);
    let keys = MockKeys::with(&["github"]);
    let mut f = Form::load(&path, &keys).unwrap();
    f.remove_key("github");
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    assert_eq!(keys.calls(), [KeyCall::Remove("github".into())]);
    assert!(!path.exists(), "a key alone writes no config file");
}

#[test]
fn a_key_that_cannot_be_stored_is_named_and_the_rest_is_saved() {
    let (_dir, path) = config_file(Some("[voice]\nwake = false\n"));
    let keys = MockKeys {
        failing: vec!["anthropic"],
        ..MockKeys::default()
    };
    let mut f = Form::load(&path, &keys).unwrap();
    f.replace_key("anthropic", Secret::new(KEY));
    f.edit("voice.wake", Input::Switch(true));
    let outcome = f.save(&path, &keys, now());
    let Outcome::Saved { unsaved_keys, .. } = &outcome else {
        panic!("the file is still saved: {outcome:?}");
    };
    assert_eq!(unsaved_keys, &["anthropic"]);
    let message = outcome.message();
    assert!(
        message.contains("Anthropic") || message.contains("anthropic"),
        "{message}"
    );
    assert!(!message.contains(KEY));
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("wake = true")
    );
}

#[test]
fn a_blank_or_unknown_key_is_never_stored() {
    let (_dir, path) = config_file(None);
    let keys = MockKeys::default();
    let mut f = Form::load(&path, &keys).unwrap();
    f.replace_key("demo", Secret::new(KEY));
    f.replace_key("no-such-key", Secret::new(KEY));
    assert!(!f.is_dirty(), "only the keys the window offers");
    f.replace_key("openai", Secret::new("   "));
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Refused(_)));
    assert!(keys.calls().is_empty());
}

#[test]
fn revert_drops_a_pending_key() {
    let keys = MockKeys::default();
    let mut f = Form::new(None, &keys).unwrap();
    f.replace_key("gemini", Secret::new(KEY));
    f.revert();
    assert!(!f.is_dirty());
    assert!(f.keys().iter().all(|k| k.pending.is_none()));
}

#[test]
fn a_secret_never_prints_its_value() {
    let s = Secret::new(KEY);
    assert!(!format!("{s:?}").contains(KEY));
    assert_eq!(s.expose(), KEY);
}

#[test]
fn a_key_says_what_save_will_do_with_it() {
    let keys = MockKeys::with(&["openai"]);
    let mut f = Form::new(None, &keys).unwrap();
    let status = |f: &Form, name: &str| {
        f.keys()
            .into_iter()
            .find(|k| k.name == name)
            .unwrap()
            .status()
    };
    assert_eq!(status(&f, "openai"), "Stored");
    f.remove_key("openai");
    assert!(status(&f, "openai").contains("removed"));
    f.replace_key("gemini", Secret::new(KEY));
    let gemini = status(&f, "gemini");
    assert!(
        gemini.contains("new one") && !gemini.contains(KEY),
        "{gemini}"
    );
}

#[test]
fn a_key_from_the_environment_says_that_changes_here_are_not_used() {
    let keys = MockKeys {
        environment: vec!["anthropic"],
        ..MockKeys::with(&["anthropic"])
    };
    let f = Form::new(None, &keys).unwrap();
    let k = f
        .keys()
        .into_iter()
        .find(|k| k.name == "anthropic")
        .unwrap();
    assert!(k.environment && k.stored);
    let status = k.status();
    assert!(status.contains("environment"), "{status}");
    assert!(status.contains("not used"), "{status}");
    let other = f.keys().into_iter().find(|k| k.name == "openai").unwrap();
    assert!(!other.environment);
}

#[test]
fn after_save_a_key_shows_what_the_store_says_not_what_was_asked() {
    // Removed from the keyring, but the environment still sets it.
    let (_dir, path) = config_file(None);
    let keys = MockKeys {
        environment: vec!["anthropic"],
        ..MockKeys::with(&["anthropic"])
    };
    let mut f = Form::load(&path, &keys).unwrap();
    f.remove_key("anthropic");
    assert!(matches!(f.save(&path, &keys, now()), Outcome::Saved { .. }));
    let k = f
        .keys()
        .into_iter()
        .find(|k| k.name == "anthropic")
        .unwrap();
    assert!(k.stored, "the environment's key is still used");
}
