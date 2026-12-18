//! `[privacy]`: apps the model must not see.

use serde::{Deserialize, Serialize};

/// Apps whose windows are blurred in every screenshot and cannot be clicked or
/// typed into. Hiding needs the overlay extension; without it no screenshot is taken
/// while this list (or the one kept from the pill menu) has an entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyConfig {
    /// Desktop IDs, e.g. `"org.signal.Signal"` (with or without `.desktop`).
    pub sensitive_apps: Vec<String>,
    /// How long "Allow once" lasts where there is no single request to tie it to
    /// (live voice).
    pub allow_minutes: u32,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            sensitive_apps: Vec::new(),
            allow_minutes: 5,
        }
    }
}
