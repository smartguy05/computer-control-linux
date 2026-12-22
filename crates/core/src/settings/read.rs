//! What each entry is in effect, and where that comes from.
//!
//! The file is read key by key: a key whose text is wrong (`silence_ms =
//! "slow"`) gets a plain [`Current::problem`] and the value it would have
//! without it, and every other entry still reads. Only a file that is not
//! TOML at all (or names a profile there is not) is an error.

use super::Value;
use crate::config::Profile;
use crate::error::Result;

/// Where a value in effect comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The config file sets it.
    File,
    /// The profile supplies it (the file does not set it).
    Profile,
    /// The built-in default.
    Default,
}

/// One entry as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Current {
    /// The value in effect.
    pub value: Value,
    pub source: Source,
    /// Why the file's text for it does not count, in plain words.
    pub problem: Option<String>,
    /// The file sets it to something other than what the profile supplies
    /// (so the profile's value does not apply).
    pub over_profile: bool,
}

/// Every entry as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The profile the file chooses.
    pub profile: Option<Profile>,
    /// What reading the file found worth telling ([`crate::config::Config::warnings`]).
    pub warnings: Vec<String>,
    values: Vec<(&'static str, Current)>,
}

impl Reading {
    /// The entry with dotted `key`.
    pub fn get(&self, key: &str) -> Option<&Current> {
        self.values.iter().find(|(k, _)| *k == key).map(|(_, c)| c)
    }
}

/// Read the config file's text (`None`: there is no file).
pub fn read(text: Option<&str>) -> Result<Reading> {
    let _ = text;
    todo!("settings: read")
}
