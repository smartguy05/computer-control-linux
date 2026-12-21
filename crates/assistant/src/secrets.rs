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

    /// A secret that is not a provider's key, by name (`"github"`: the token
    /// problem reports are filed with). `None` by default, so implementors that
    /// keep no such secrets need not change. Never log the result or put it in
    /// an error.
    fn named(&self, name: &str) -> Option<String> {
        let _ = name;
        None
    }
}

/// No keys at all (the demo, and tests).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSecrets;

impl Secrets for NoSecrets {
    fn get(&self, _provider: ProviderKind) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_secrets_has_no_named_ones_either() {
        assert_eq!(NoSecrets.named("github"), None);
        assert_eq!(NoSecrets.get(ProviderKind::OpenAi), None);
    }
}
