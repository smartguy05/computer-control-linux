//! API keys, from wherever the platform keeps them. `cclinux` implements
//! [`Secrets`] with environment variables and the GNOME keyring; a Windows binary
//! would use the Credential Manager. The assistant only ever asks for a key by
//! provider: it never stores, logs or puts one in an error.

use cc_core::config::ProviderKind;

/// Where the assistant gets API keys. Object-safe: passed around as
/// `Arc<dyn Secrets>`.
pub trait Secrets: Send + Sync {
    /// The key for `provider`, if there is one. `None` for
    /// [`ProviderKind::Demo`]. Never log the result or put it in an error.
    fn get(&self, provider: ProviderKind) -> Option<String>;
}

/// No keys at all (the demo, and tests).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSecrets;

impl Secrets for NoSecrets {
    fn get(&self, _provider: ProviderKind) -> Option<String> {
        None
    }
}
