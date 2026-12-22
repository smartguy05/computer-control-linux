//! API keys and named secrets (the `github` token for problem reports):
//! environment variable first, then the Secret Service (GNOME keyring).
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

    fn named(&self, name: &str) -> Option<String> {
        named(name)
    }

    /// For the settings window. The error never holds the value.
    fn store(&self, name: &str, value: &cc_core::settings::Secret) -> cc_core::Result<()> {
        named_entry(name)
            .and_then(|e| e.set_password(value.expose().trim()))
            .map_err(|_| {
                cc_core::CoreError::Config(format!(
                    "the keyring could not keep the {name} key (is gnome-keyring running?)"
                ))
            })
    }

    /// For the settings window: from the keyring (a key set in the
    /// environment stays until the environment changes).
    fn remove(&self, name: &str) -> cc_core::Result<()> {
        match named_entry(name).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(cc_core::CoreError::Config(format!(
                "the keyring could not remove the {name} key"
            ))),
        }
    }
}

/// A named secret's keyring entry (`github`: the problem reports' token).
fn named_entry(name: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, name)
}

/// A named secret (`github`): `CCLINUX_GITHUB_TOKEN`, then the keyring.
pub fn named(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(cc_core::app::current().secret_var(name))
        && !v.trim().is_empty()
    {
        return Some(v.trim().to_string());
    }
    named_entry(name)
        .ok()?
        .get_password()
        .ok()
        .filter(|k| !k.trim().is_empty())
}

/// Where a named secret comes from (never the secret itself).
pub fn named_source(name: &str) -> Option<&'static str> {
    let var = cc_core::app::current().secret_var(name);
    if std::env::var(var).is_ok_and(|v| !v.trim().is_empty()) {
        return Some("environment");
    }
    named_entry(name)
        .ok()?
        .get_password()
        .ok()
        .filter(|k| !k.is_empty())
        .map(|_| "keyring")
}

/// Read a named secret (`github`) from stdin into the keyring.
pub fn set_named_interactive(name: &str) -> anyhow::Result<()> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        print!("Paste the {name} token and press Enter: ");
        std::io::stdout().flush()?;
    }
    let mut line = String::new();
    stdin.lock().read_line(&mut line)?;
    let token = line.trim();
    anyhow::ensure!(!token.is_empty(), "no token entered");
    named_entry(name)?
        .set_password(token)
        .context("saving to the keyring (is gnome-keyring running?)")?;
    println!("Saved the {name} token in your keyring.");
    Ok(())
}

pub fn clear_named(name: &str) -> anyhow::Result<()> {
    match named_entry(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {
            println!("Removed the {name} token.");
            Ok(())
        }
        Err(e) => Err(e.into()),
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
