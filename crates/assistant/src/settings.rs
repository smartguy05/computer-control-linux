//! The settings window's assistant-side half: the keys through [`Secrets`]
//! ([`SecretKeys`]) and what the running session is doing ([`Activity`]), so
//! a saved change can ask before a restart (`cc_core::settings::apply`).

use crate::{Secrets, UiEvent};
use cc_core::settings::{Busy, Keys, Secret};
use std::sync::Arc;

/// [`Keys`] over the platform's [`Secrets`]: provider keys by
/// `ProviderKind::key_name()` (`get`), other names (`"github"`) by `named`.
/// Never hands a value back.
pub struct SecretKeys(pub Arc<dyn Secrets>);

impl Keys for SecretKeys {
    fn stored(&self, name: &str) -> bool {
        let _ = name;
        todo!("settings: SecretKeys::stored")
    }

    fn replace(&self, name: &str, value: &Secret) -> cc_core::Result<()> {
        let _ = (name, value);
        todo!("settings: SecretKeys::replace")
    }

    fn remove(&self, name: &str) -> cc_core::Result<()> {
        let _ = name;
        todo!("settings: SecretKeys::remove")
    }
}

/// What the session is doing, followed from the UI events the panel gets.
#[derive(Debug, Default)]
pub struct Activity {
    _todo: (),
}

impl Activity {
    /// Follow one event.
    pub fn observe(&mut self, event: &UiEvent) {
        let _ = event;
        todo!("settings: Activity::observe")
    }

    /// What is running now.
    pub fn busy(&self) -> Busy {
        todo!("settings: Activity::busy")
    }
}
