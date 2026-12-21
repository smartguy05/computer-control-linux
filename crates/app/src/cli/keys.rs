//! `cclinux key set|clear|status`: provider API keys, and the `github` token
//! problem reports are filed with, in the keyring.

use super::KeyAction;
use crate::secrets;
use anyhow::bail;
use cc_core::config::ProviderKind;

/// The named secrets that are not a provider's key.
const NAMED: &[&str] = &["github"];

pub(super) fn run(action: KeyAction) -> anyhow::Result<()> {
    match action {
        KeyAction::Set { provider: p } => match named(&p) {
            Some(name) => secrets::set_named_interactive(name),
            None => secrets::set_interactive(provider(&p)?),
        },
        KeyAction::Clear { provider: p } => match named(&p) {
            Some(name) => secrets::clear_named(name),
            None => secrets::clear(provider(&p)?),
        },
        KeyAction::Status => {
            for p in [
                ProviderKind::Anthropic,
                ProviderKind::OpenAi,
                ProviderKind::Gemini,
            ] {
                let state = match secrets::source(p) {
                    Some(s) => format!("available ({s})"),
                    None => "missing".into(),
                };
                println!("{:<10} {state}", p.key_name());
            }
            for name in NAMED {
                let state = match secrets::named_source(name) {
                    Some(s) => format!("available ({s})"),
                    None => "missing (only needed for problem reports)".into(),
                };
                println!("{name:<10} {state}");
            }
            Ok(())
        }
    }
}

fn named(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    NAMED.iter().copied().find(|n| *n == name)
}

fn provider(name: &str) -> anyhow::Result<ProviderKind> {
    Ok(match name.to_ascii_lowercase().as_str() {
        "anthropic" | "claude" => ProviderKind::Anthropic,
        "openai" | "gpt" => ProviderKind::OpenAi,
        "gemini" | "google" => ProviderKind::Gemini,
        other => bail!("unknown provider `{other}` (anthropic, openai, gemini, github)"),
    })
}
