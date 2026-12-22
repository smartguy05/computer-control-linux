//! What each entry is in effect, and where that comes from.
//!
//! The file is read key by key: a key whose text is wrong (`silence_ms =
//! "slow"`) gets a plain [`Current::problem`] and the value it would have
//! without it, and every other entry still reads. Only a file that is not
//! TOML at all (or names a profile there is not) is an error.

use super::{Entry, Value, entries};
use crate::config::{self, Config, Profile};
use crate::error::{CoreError, Result};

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

/// The message for a file that is not TOML.
pub(crate) fn not_toml(e: impl std::fmt::Display) -> CoreError {
    CoreError::Config(format!(
        "the settings file is not written correctly, so it cannot be changed here; \
         fix it by hand first ({e})"
    ))
}

/// Read the config file's text (`None`: there is no file).
pub fn read(text: Option<&str>) -> Result<Reading> {
    let file: toml::Table = match text {
        Some(t) => t.parse().map_err(not_toml)?,
        None => toml::Table::new(),
    };
    let profile = match file.get("profile") {
        None => None,
        Some(name) => {
            let line = toml::Table::from_iter([("profile".to_string(), name.clone())]);
            config::parse(&line.to_string())?.profile
        }
    };
    let (clean, problems) = without_bad_lines(&file);
    let cfg = config::parse(&clean.to_string())?;
    let resolved = toml::Table::try_from(&cfg).map_err(|e| CoreError::Config(e.to_string()))?;
    let supplied = profile.map(config::profile_defaults).unwrap_or_default();
    let values = entries()
        .iter()
        .map(|e| {
            let value = in_effect(&cfg, &resolved, e);
            let from_profile = lookup(&supplied, e).and_then(Value::from_toml);
            // A line the config does not take still counts as the file's:
            // "back to default" removes it.
            let source = if sets(&file, e) {
                Source::File
            } else if from_profile.is_some() {
                Source::Profile
            } else {
                Source::Default
            };
            let over_profile =
                source == Source::File && from_profile.as_ref().is_some_and(|p| !p.same(&value));
            let problem = problems
                .iter()
                .find(|(k, _)| *k == e.key)
                .map(|(_, p)| p.clone())
                .or_else(|| {
                    // A value the config takes but the window would not offer.
                    (source == Source::File)
                        .then(|| e.check(&value).err())
                        .flatten()
                });
            let current = Current {
                value,
                source,
                problem,
                over_profile,
            };
            (e.key, current)
        })
        .collect();
    Ok(Reading {
        profile,
        warnings: cfg.warnings,
        values,
    })
}

/// The value in effect for one entry of `text`: one parse when the whole
/// file is good (what the form's every keystroke needs), else [`read`].
pub(crate) fn value_of(text: &str, e: &Entry) -> Result<Value> {
    if let Ok(cfg) = config::parse(text)
        && let Ok(resolved) = toml::Table::try_from(&cfg)
    {
        return Ok(in_effect(&cfg, &resolved, e));
    }
    Ok(read(Some(text))?
        .get(e.key)
        .map(|c| c.value.clone())
        .unwrap_or(Value::Text(String::new())))
}

/// The file without the lines the config does not take, and a plain problem
/// for each such line of an entry.
fn without_bad_lines(file: &toml::Table) -> (toml::Table, Vec<(&'static str, String)>) {
    let mut clean = file.clone();
    let mut problems = Vec::new();
    for (name, item) in file {
        if name == "profile" {
            continue;
        }
        match item {
            toml::Value::Table(table) => {
                for (key, value) in table {
                    let one = toml::Table::from_iter([(key.clone(), value.clone())]);
                    if takes(name, toml::Value::Table(one)) {
                        continue;
                    }
                    if let Some(t) = clean.get_mut(name).and_then(|t| t.as_table_mut()) {
                        t.remove(key);
                    }
                    if let Some(e) = super::entry(&format!("{name}.{key}")) {
                        let why = Value::from_toml(value)
                            .and_then(|v| e.check(&v).err())
                            .unwrap_or_else(|| {
                                format!("{}: the file's value cannot be used.", e.label)
                            });
                        problems.push((e.key, why));
                    }
                }
            }
            other => {
                if !takes(name, other.clone()) {
                    clean.remove(name);
                }
            }
        }
    }
    (clean, problems)
}

/// Whether the config takes `value` as its top-level `name`.
fn takes(name: &str, value: toml::Value) -> bool {
    toml::Value::Table(toml::Table::from_iter([(name.to_string(), value)]))
        .try_into::<Config>()
        .is_ok()
}

/// The entry's value in `table` (shaped like the config file), if set there.
fn lookup<'a>(table: &'a toml::Table, e: &Entry) -> Option<&'a toml::Value> {
    table.get(e.table())?.as_table()?.get(e.name())
}

/// Whether the file sets the entry (`confirm_each_step` counts as `confirm`).
fn sets(file: &toml::Table, e: &Entry) -> bool {
    lookup(file, e).is_some()
        || (e.key == "control.confirm"
            && file
                .get("control")
                .and_then(|c| c.as_table())
                .is_some_and(|c| c.contains_key("confirm_each_step")))
}

/// The value the config resolves to for the entry.
fn in_effect(cfg: &Config, resolved: &toml::Table, e: &Entry) -> Value {
    if e.key == "control.confirm" {
        let word = toml::Value::try_from(cfg.control.confirm_policy())
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        return Value::Text(word);
    }
    lookup(resolved, e)
        .and_then(Value::from_toml)
        .map(Value::shortest)
        .unwrap_or(Value::Text(String::new()))
}
