//! Shared by the settings form tests: a key store that records what it is
//! asked, and a config file in a temporary folder.

#![allow(dead_code)]

use cc_core::settings::{Keys, Secret};
use cc_core::{CoreError, Result};
use std::path::PathBuf;
use std::sync::Mutex;

/// What a [`MockKeys`] was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCall {
    Replace(String, String),
    Remove(String),
}

/// Keys kept in memory; `failing` names refuse to be stored.
#[derive(Default)]
pub struct MockKeys {
    pub stored: Mutex<Vec<String>>,
    pub calls: Mutex<Vec<KeyCall>>,
    pub failing: Vec<&'static str>,
    /// Set by the environment: stored whatever the keyring holds.
    pub environment: Vec<&'static str>,
}

impl MockKeys {
    pub fn with(names: &[&str]) -> Self {
        Self {
            stored: Mutex::new(names.iter().map(|n| n.to_string()).collect()),
            ..Self::default()
        }
    }

    pub fn calls(&self) -> Vec<KeyCall> {
        self.calls.lock().unwrap().clone()
    }
}

impl Keys for MockKeys {
    fn stored(&self, name: &str) -> bool {
        self.environment.contains(&name) || self.stored.lock().unwrap().iter().any(|n| n == name)
    }

    fn in_environment(&self, name: &str) -> bool {
        self.environment.contains(&name)
    }

    fn replace(&self, name: &str, value: &Secret) -> Result<()> {
        self.calls
            .lock()
            .unwrap()
            .push(KeyCall::Replace(name.into(), value.expose().into()));
        if self.failing.contains(&name) {
            return Err(CoreError::Config("the keyring is locked".into()));
        }
        self.stored.lock().unwrap().push(name.into());
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<()> {
        self.calls
            .lock()
            .unwrap()
            .push(KeyCall::Remove(name.into()));
        self.stored.lock().unwrap().retain(|n| n != name);
        Ok(())
    }
}

/// A config file holding `text` (none when `None`) in a fresh folder.
pub fn config_file(text: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    if let Some(text) = text {
        std::fs::write(&path, text).unwrap();
    }
    (dir, path)
}

pub fn now() -> jiff::Timestamp {
    "2026-12-21T10:15:00Z".parse().unwrap()
}
