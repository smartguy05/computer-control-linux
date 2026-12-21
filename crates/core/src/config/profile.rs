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
use crate::error::{CoreError, Result};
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
    let text = match profile {
        Profile::EyesFree => EYES_FREE,
    };
    text.parse()
        .expect("the eyes-free profile's table is valid TOML")
}

/// SPEC §3, adjusted. `silence_ms` and `long_pause_ms` are left out on purpose.
const EYES_FREE: &str = r#"
[voice]
wake = true
greet = true
follow_up_ms = 30000
turn_check = "if_key"
cue_volume = 1.5
cues = true
state_cues = true
tts = "openai"
tts_style = "calm, clear, unhurried"
speech_rate = 0.9
narrate = true
narrate_steps = true
describe_for_listening = true

[control]
screen_context = true
allow_actions = true
confirm = "risky"
approve_by = "voice"
pace = "guided"

[memory]
learn = true

[ui]
big_key = "Scroll_Lock"
scale = 2.0
high_contrast = true
"#;

/// Parse a config file's text: its `profile`'s defaults under the keys the
/// text sets. Text without `profile` parses exactly as before.
pub fn parse(text: &str) -> Result<Config> {
    let file: toml::Table = text.parse().map_err(config_error)?;
    let merged = match file.get("profile") {
        None => file,
        Some(name) => {
            let profile: Profile = name.clone().try_into().map_err(config_error)?;
            under(defaults(profile), file)
        }
    };
    toml::Value::Table(merged).try_into().map_err(config_error)
}

fn config_error(e: impl std::fmt::Display) -> CoreError {
    CoreError::Config(e.to_string())
}

/// `file` laid over `base`: tables merge key by key, any other value in the
/// file replaces the base's.
fn under(mut base: toml::Table, file: toml::Table) -> toml::Table {
    // `confirm_each_step` counts only when `confirm` is not set: a file that
    // says it has chosen, so the profile's `confirm` must not overrule it.
    if let Some(control) = file.get("control").and_then(|c| c.as_table())
        && control.contains_key("confirm_each_step")
        && !control.contains_key("confirm")
        && let Some(base_control) = base.get_mut("control").and_then(|c| c.as_table_mut())
    {
        base_control.remove("confirm");
    }
    merge(&mut base, file);
    base
}

fn merge(base: &mut toml::Table, file: toml::Table) {
    for (key, value) in file {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(b)), toml::Value::Table(f)) => merge(b, f),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// What `<app> config` prints: the resolved settings as TOML, headed by a
/// comment that says which profile is on (nothing about profiles when none is).
pub fn describe(config: &Config) -> String {
    let body = toml::to_string_pretty(config).unwrap_or_default();
    match config.profile {
        None => body,
        Some(p) => format!(
            "# The {} profile is on: it supplies the values your file does not set.\n\
             # These are the resolved settings.\n{body}",
            p.name()
        ),
    }
}
