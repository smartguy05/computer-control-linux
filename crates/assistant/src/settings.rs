//! The settings window's assistant-side half: the keys through [`Secrets`]
//! ([`SecretKeys`]) and what the running session is doing ([`Activity`]), so
//! a saved change can ask before a restart (`cc_core::settings::apply`).

use crate::{ConfirmId, Secrets, UiEvent};
use cc_core::config::{Config, ProviderKind};
use cc_core::event::WorkerId;
use cc_core::settings::{Busy, Keys, Secret, key_name};
use cc_core::workers::is_background;
use cc_core::{AgentEvent, CoreError};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// [`Keys`] over the platform's [`Secrets`]: provider keys by
/// `ProviderKind::key_name()` (`get`), other names (`"github"`) by `named`.
/// Never hands a value back.
pub struct SecretKeys(pub Arc<dyn Secrets>);

/// The provider whose key is `name`.
fn provider(name: &str) -> Option<ProviderKind> {
    [
        ProviderKind::Anthropic,
        ProviderKind::OpenAi,
        ProviderKind::Gemini,
    ]
    .into_iter()
    .find(|p| p.key_name() == name)
}

/// Only the keys the window offers.
fn offered(name: &str) -> cc_core::Result<()> {
    match key_name(name) {
        Some(_) => Ok(()),
        None => Err(CoreError::Config(format!(
            "{name} is not a key the settings window keeps"
        ))),
    }
}

impl Keys for SecretKeys {
    fn stored(&self, name: &str) -> bool {
        match provider(name) {
            Some(p) => self.0.get(p).is_some(),
            None => key_name(name).is_some() && self.0.named(name).is_some(),
        }
    }

    fn in_environment(&self, name: &str) -> bool {
        key_name(name).is_some() && self.0.in_environment(name)
    }

    fn replace(&self, name: &str, value: &Secret) -> cc_core::Result<()> {
        offered(name)?;
        if value.is_blank() {
            return Err(CoreError::Config(format!("the {name} key is empty")));
        }
        self.0.store(name, value)
    }

    fn remove(&self, name: &str) -> cc_core::Result<()> {
        offered(name)?;
        self.0.remove(name)
    }
}

/// Whether settings `cfg` can start the assistant with the keys in `secrets`
/// (checked before a restart for new settings: `cc_core::settings::apply::checked`).
/// `Err` says what to fix, in plain words, never with a key in it.
pub fn can_start(cfg: &Config, secrets: &dyn Secrets) -> Result<(), String> {
    let provider = cfg.model.provider;
    let key = secrets.get(provider);
    if provider != ProviderKind::Demo && key.is_none() {
        let local = provider == ProviderKind::OpenAi && !cfg.model.endpoint.is_empty();
        if !local {
            let label = key_name(provider.key_name())
                .map(|k| k.label)
                .unwrap_or("model's key");
            return Err(format!(
                "no {label} is stored for the model chosen; add it on the Keys page, or \
                 choose another model"
            ));
        }
    }
    cc_providers::chat_model(&cfg.model, key)
        .map(|_| ())
        .map_err(|_| "the model chosen cannot be used with these settings".to_string())
}

/// What the session is doing, followed from the UI events the panel gets.
#[derive(Debug, Default)]
pub struct Activity {
    /// Foreground requests started and not finished.
    turns: HashSet<WorkerId>,
    /// Cards and countdowns waiting for an answer, by card.
    approvals: HashMap<ConfirmId, WorkerId>,
    /// Background tasks running or queued.
    background: usize,
}

impl Activity {
    /// Follow one event.
    pub fn observe(&mut self, event: &UiEvent) {
        match event {
            UiEvent::Agent(e) => match e {
                AgentEvent::Started { worker, .. } if !is_background(*worker) => {
                    self.turns.insert(*worker);
                }
                AgentEvent::Finished { worker } => {
                    self.turns.remove(worker);
                    self.approvals.retain(|_, w| w != worker);
                }
                AgentEvent::Executed { worker, .. } | AgentEvent::Skipped { worker, .. } => {
                    self.approvals.retain(|_, w| w != worker);
                }
                _ => {}
            },
            UiEvent::Confirm { id, worker, .. } | UiEvent::Review { id, worker, .. } => {
                self.approvals.insert(*id, *worker);
            }
            UiEvent::DismissCard(id) => {
                self.approvals.remove(id);
            }
            UiEvent::Background(n) => self.background = *n,
            _ => {}
        }
    }

    /// What is running now.
    pub fn busy(&self) -> Busy {
        Busy {
            turn: !self.turns.is_empty(),
            approval: !self.approvals.is_empty(),
            background: self.background > 0,
        }
    }
}
