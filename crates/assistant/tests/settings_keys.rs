//! The settings window's keys through the platform's `Secrets`: stored or
//! not by name, replaced and removed through it, never handed back.

use cc_assistant::Secrets;
use cc_assistant::settings::SecretKeys;
use cc_core::config::ProviderKind;
use cc_core::settings::{KEYS, Keys, Secret};
use cc_core::{CoreError, Result};
use std::sync::{Arc, Mutex};

const KEY: &str = "sk-test-not-a-real-key-1234567890";

/// Keys in memory, by name, recording what was stored.
#[derive(Default)]
struct Store {
    keys: Mutex<Vec<(String, String)>>,
}

impl Store {
    fn value(&self, name: &str) -> Option<String> {
        let keys = self.keys.lock().unwrap();
        keys.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
    }
}

impl Secrets for Store {
    fn get(&self, provider: ProviderKind) -> Option<String> {
        self.value(provider.key_name())
    }
    fn named(&self, name: &str) -> Option<String> {
        self.value(name)
    }
    fn store(&self, name: &str, value: &Secret) -> Result<()> {
        let mut keys = self.keys.lock().unwrap();
        keys.retain(|(n, _)| n != name);
        keys.push((name.into(), value.expose().into()));
        Ok(())
    }
    fn remove(&self, name: &str) -> Result<()> {
        self.keys.lock().unwrap().retain(|(n, _)| n != name);
        Ok(())
    }
}

#[test]
fn provider_keys_and_named_secrets_are_both_seen_as_stored() {
    let store = Arc::new(Store::default());
    store.store("openai", &Secret::new(KEY)).unwrap();
    store.store("github", &Secret::new(KEY)).unwrap();
    let keys = SecretKeys(store.clone());
    assert!(keys.stored("openai"), "by ProviderKind::key_name");
    assert!(keys.stored("github"), "by name");
    assert!(!keys.stored("anthropic"));
    for k in KEYS {
        let _ = keys.stored(k.name); // every offered key can be asked about
    }
}

#[test]
fn replace_and_remove_go_through_secrets() {
    let store = Arc::new(Store::default());
    let keys = SecretKeys(store.clone());
    keys.replace("gemini", &Secret::new(KEY)).unwrap();
    assert_eq!(store.get(ProviderKind::Gemini).as_deref(), Some(KEY));
    keys.remove("gemini").unwrap();
    assert!(!keys.stored("gemini"));
}

#[test]
fn a_platform_that_cannot_store_keys_refuses_in_plain_words_without_the_key() {
    let keys = SecretKeys(Arc::new(cc_assistant::NoSecrets));
    let err = keys.replace("openai", &Secret::new(KEY)).unwrap_err();
    assert!(matches!(err, CoreError::Config(_)));
    assert!(!err.to_string().contains(KEY), "{err}");
    assert!(keys.remove("openai").is_err());
    assert!(!keys.stored("openai"));
}

#[test]
fn the_demo_and_unknown_names_are_never_stored() {
    let store = Arc::new(Store::default());
    let keys = SecretKeys(store.clone());
    assert!(keys.replace("demo", &Secret::new(KEY)).is_err());
    assert!(keys.replace("no-such-key", &Secret::new(KEY)).is_err());
    assert!(keys.replace("openai", &Secret::new("  ")).is_err(), "blank");
    assert!(store.keys.lock().unwrap().is_empty());
}
