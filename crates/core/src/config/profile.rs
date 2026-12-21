//! `profile = "eyes_free"`: one switch that supplies defaults for the keys a
//! user's file does not set (SPEC §3). Anything the file sets explicitly wins.
//!
//! The profile is a TOML table of its own ([`defaults`]). [`parse`] reads the
//! file to a `toml::Table`, lays the file over the profile's table key by key
//! (tables merge, values in the file replace the profile's), and only then
//! deserializes, so "set in the file" is decided on the text, not on whether a
//! value happens to equal its default. A new install without the key is
//! exactly as before: the safety defaults stay off.
//!
//! The profile never lowers `voice.silence_ms` or `voice.long_pause_ms`: slow
//! speech with pauses must not be cut off. `voice.turn_check` is `"if_key"`
//! ([`super::TurnCheck::IfKey`]): cc-core cannot see keys, so the assistant
//! resolves it.

use super::Config;
use crate::error::Result;
use serde::{Deserialize, Serialize};

/// A named set of defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    /// For a user who listens instead of looks: voice alone, spoken approvals,
    /// each step announced, the screen described for a listener.
    EyesFree,
}

impl Profile {
    /// How the config file names it (`"eyes_free"`).
    pub fn name(self) -> &'static str {
        match self {
            Self::EyesFree => "eyes_free",
        }
    }
}

/// The keys `profile` sets, as a TOML table shaped like the config file.
pub fn defaults(profile: Profile) -> toml::Table {
    let _ = profile;
    todo!("config::profile::defaults")
}

/// Parse a config file's text: its `profile`'s defaults under the keys the
/// text sets. Text without `profile` parses exactly as before.
pub fn parse(text: &str) -> Result<Config> {
    let _ = text;
    todo!("config::profile::parse")
}

/// What `<app> config` prints: the resolved settings as TOML, headed by a
/// comment that says which profile is on (nothing about profiles when none is).
pub fn describe(config: &Config) -> String {
    let _ = config;
    todo!("config::profile::describe")
}
