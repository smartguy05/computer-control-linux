//! API keys and the GitHub token in the window: never read into it. An entry
//! only says "stored" or "not stored" and offers replace and remove through
//! [`Keys`] (cc-assistant's `Secrets` behind `cc_assistant::settings::SecretKeys`).
//! A [`Secret`] has no `Display`, and its `Debug` hides the value, so a key
//! never reaches a log line, an error, the form's text or the file.

use crate::error::Result;

/// A key the window can replace or remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyName {
    /// The keyring entry's name: a provider's `key_name()` or `"github"`.
    pub name: &'static str,
    /// Plain words ("OpenAI key").
    pub label: &'static str,
    /// One sentence: what it is for.
    pub help: &'static str,
}

/// Every key the window offers.
pub const KEYS: &[KeyName] = &[
    KeyName {
        name: "anthropic",
        label: "Anthropic key",
        help: "Lets the assistant use Anthropic's Claude.",
    },
    KeyName {
        name: "openai",
        label: "OpenAI key",
        help: "Lets the assistant use OpenAI, and OpenAI's voice and speech to words.",
    },
    KeyName {
        name: "gemini",
        label: "Google Gemini key",
        help: "Lets the assistant use Google Gemini, and Google's pictures.",
    },
    KeyName {
        name: "github",
        label: "GitHub token for problem reports",
        help: "Lets problem reports reach your helper's private GitHub place.",
    },
];

/// The key the window offers as `name`.
pub fn key_name(name: &str) -> Option<&'static KeyName> {
    KEYS.iter().find(|k| k.name == name)
}

/// A key typed into the window, on its way to the keyring.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Secret {
        Secret(value.into())
    }

    /// The value, for the keyring only.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Nothing but spaces.
    pub fn is_blank(&self) -> bool {
        self.0.trim().is_empty()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(hidden)")
    }
}

/// Where keys are kept. Never returns a key's value.
pub trait Keys: Send + Sync {
    /// Whether `name` has a value (environment or keyring).
    fn stored(&self, name: &str) -> bool;
    /// Whether the environment sets `name`: it then wins over the keyring,
    /// so replacing or removing it here is not used.
    fn in_environment(&self, _name: &str) -> bool {
        false
    }
    /// Store `value` as `name`, replacing any value.
    fn replace(&self, name: &str, value: &Secret) -> Result<()>;
    /// Remove `name` from the keyring.
    fn remove(&self, name: &str) -> Result<()>;
}
