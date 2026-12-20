//! API keys: environment variable first, then the Secret Service (GNOME keyring).
//! Keys are never written to the config file or logged.

use anyhow::Context;
use cc_core::config::ProviderKind;
use std::io::{BufRead, IsTerminal, Write};

const SERVICE: &str = "cclinux";

fn entry(p: ProviderKind) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, p.key_name())
}

/// The keys as the assistant asks for them: [`get`] behind `cc_assistant::Secrets`.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyStore;

impl cc_assistant::Secrets for KeyStore {
    fn get(&self, provider: ProviderKind) -> Option<String> {
        get(provider)
    }
}

/// The key for a provider, if any.
pub fn get(p: ProviderKind) -> Option<String> {
    if p == ProviderKind::Demo {
        return None;
    }
    if let Ok(v) = std::env::var(p.env_var())
        && !v.trim().is_empty()
    {
        return Some(v.trim().to_string());
    }
    entry(p).ok()?.get_password().ok().filter(|k| !k.is_empty())
}

/// Where a key comes from, for `cclinux key status` (never the key itself).
pub fn source(p: ProviderKind) -> Option<&'static str> {
    if std::env::var(p.env_var()).is_ok_and(|v| !v.trim().is_empty()) {
        return Some("environment");
    }
    entry(p)
        .ok()?
        .get_password()
        .ok()
        .filter(|k| !k.is_empty())
        .map(|_| "keyring")
}

/// Read a key from stdin (hidden by the terminal only if piped; we never echo it back).
pub fn set_interactive(p: ProviderKind) -> anyhow::Result<()> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        print!("Paste your {} API key and press Enter: ", p.key_name());
        std::io::stdout().flush()?;
    }
    let mut line = String::new();
    stdin.lock().read_line(&mut line)?;
    let key = line.trim();
    anyhow::ensure!(!key.is_empty(), "no key entered");
    entry(p)?
        .set_password(key)
        .context("saving to the keyring (is gnome-keyring running?)")?;
    println!("Saved the {} key in your keyring.", p.key_name());
    Ok(())
}

pub fn clear(p: ProviderKind) -> anyhow::Result<()> {
    match entry(p)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {
            println!("Removed the {} key.", p.key_name());
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}
