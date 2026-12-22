//! The config file's new text after the window's edits, with `toml_edit`:
//! comments, order, spacing and keys the window does not know are kept.
//!
//! Rules (as `ccwin setup` already follows, so its `setup/edit.rs` can call
//! this instead):
//! - a key set to what it would be without the line (the profile's value, or
//!   the default; with the rest of the file as it is) is not written, and an
//!   existing line for it is removed;
//! - a key set to anything else is written in its table (made when missing),
//!   an existing line changed in place;
//! - [`Edit::Remove`] removes the key's line (back to the profile or default);
//! - the approval setting (`control.confirm`) also takes the old
//!   `confirm_each_step` line with it, which reading counts as its line: back
//!   to default then really is the default, and a set value is the only one;
//! - [`Edit::Profile`] puts `profile = "<name>"` first, above every table, or
//!   removes it, and touches nothing else;
//! - the result is parsed and every edited value checked against its entry
//!   before it is returned: a bad edit is refused with a plain message naming
//!   the setting, and an existing file that is not TOML is refused as it is.
//!
//! The same edits over their own result give the same text.

use super::read::{not_toml, read, value_of};
use super::{Entry, Value, entry};
use crate::config::Profile;
use crate::error::{CoreError, Result};
use toml_edit::{DocumentMut, Item, Table};

/// One change to the file.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Set dotted `key` to `value`.
    Set { key: String, value: Value },
    /// Remove dotted `key` (back to the profile's value or the default).
    Remove { key: String },
    /// Choose a profile, or none.
    Profile(Option<Profile>),
}

impl Edit {
    pub fn set(key: &str, value: Value) -> Edit {
        Edit::Set {
            key: key.to_string(),
            value,
        }
    }

    pub fn remove(key: &str) -> Edit {
        Edit::Remove {
            key: key.to_string(),
        }
    }
}

/// The text for `edits` over `existing` (`None`: no file yet).
pub fn apply(existing: Option<&str>, edits: &[Edit]) -> Result<String> {
    let text = edited(existing, edits)?;
    validate(&text)?;
    Ok(text)
}

/// [`apply`] without the last check of the whole result: what the form shows
/// while a line elsewhere in the file still has a problem.
pub(crate) fn edited(existing: Option<&str>, edits: &[Edit]) -> Result<String> {
    let original = existing.unwrap_or("");
    let mut doc: DocumentMut = original.parse().map_err(not_toml)?;
    let mut changed = false;
    // The profile first: what a line would be without it depends on it.
    let profile = edits.iter().rev().find_map(|e| match e {
        Edit::Profile(p) => Some(*p),
        _ => None,
    });
    if let Some(p) = profile {
        changed |= set_profile(&mut doc, p);
    }
    for e in edits {
        match e {
            Edit::Set { key, value } => {
                let entry = known(key)?;
                entry.check(value).map_err(CoreError::Config)?;
                changed |= set(&mut doc, entry, value)?;
            }
            Edit::Remove { key } => changed |= remove(&mut doc, known(key)?),
            Edit::Profile(_) => {}
        }
    }
    Ok(if changed {
        doc.to_string()
    } else {
        original.to_string()
    })
}

/// The whole text must parse as a config; when it does not, the first entry
/// with a problem says why in plain words.
pub(crate) fn validate(text: &str) -> Result<()> {
    let Err(e) = crate::config::parse(text) else {
        return Ok(());
    };
    let reading = read(Some(text))?;
    let why = super::entries()
        .iter()
        .find_map(|en| reading.get(en.key).and_then(|c| c.problem.clone()));
    Err(match why {
        Some(why) => CoreError::Config(why),
        None => e,
    })
}

fn known(key: &str) -> Result<&'static Entry> {
    entry(key).ok_or_else(|| CoreError::Config(format!("there is no setting called {key}")))
}

/// Choose `profile` or none: its line first, above every table.
fn set_profile(doc: &mut DocumentMut, profile: Option<Profile>) -> bool {
    let root = doc.as_table_mut();
    match profile {
        None => root.remove("profile").is_some(),
        Some(p) if root.get("profile").and_then(|i| i.as_str()) == Some(p.name()) => false,
        Some(p) => {
            root.insert("profile", toml_edit::value(p.name()));
            root.sort_values_by(|a, _, b, _| (a.get() != "profile").cmp(&(b.get() != "profile")));
            true
        }
    }
}

/// Set the entry's line, or drop it when the value is what applies without it.
fn set(doc: &mut DocumentMut, entry: &Entry, value: &Value) -> Result<bool> {
    let mut without = doc.clone();
    let had = remove(&mut without, entry);
    let applies = value_of(&without.to_string(), entry)?;
    if applies.same(value) {
        if had {
            *doc = without;
        }
        return Ok(had);
    }
    let empty = doc.to_string().trim().is_empty();
    let legacy = remove_legacy(doc, entry);
    let table = table_in(doc.as_table_mut(), entry.table(), empty)?;
    let changed = match table.get_mut(entry.name()) {
        Some(item) => match item.as_value_mut() {
            Some(old) if plain(old).is_some_and(|v| v.same(value)) => false,
            Some(old) => {
                let decor = old.decor().clone();
                *old = value.to_edit();
                *old.decor_mut() = decor;
                true
            }
            None => {
                *item = Item::Value(value.to_edit());
                true
            }
        },
        None => {
            table.insert(entry.name(), Item::Value(value.to_edit()));
            true
        }
    };
    Ok(changed || legacy)
}

/// The old line that reading counts as `control.confirm`'s.
const LEGACY_CONFIRM: &str = "confirm_each_step";

/// Remove the entry's line; whether there was one.
fn remove(doc: &mut DocumentMut, entry: &Entry) -> bool {
    let line = doc
        .get_mut(entry.table())
        .and_then(|t| t.as_table_like_mut())
        .is_some_and(|t| t.remove(entry.name()).is_some());
    remove_legacy(doc, entry) || line
}

/// For `control.confirm`: remove the old `confirm_each_step` line; whether
/// there was one.
fn remove_legacy(doc: &mut DocumentMut, entry: &Entry) -> bool {
    entry.key == "control.confirm"
        && doc
            .get_mut(entry.table())
            .and_then(|t| t.as_table_like_mut())
            .is_some_and(|t| t.remove(LEGACY_CONFIRM).is_some())
}

/// The table `name` at the top of the file, made when it is not there.
fn table_in<'a>(
    root: &'a mut Table,
    name: &str,
    first: bool,
) -> Result<&'a mut dyn toml_edit::TableLike> {
    if !root.contains_key(name) {
        let mut t = Table::new();
        if !first {
            t.decor_mut().set_prefix("\n");
        }
        root.insert(name, Item::Table(t));
    }
    root.get_mut(name)
        .and_then(|i| i.as_table_like_mut())
        .ok_or_else(|| {
            CoreError::Config(format!(
                "`{name}` in the settings file is not a [{name}] section; fix it by hand first"
            ))
        })
}

/// A value of the file as the form holds it.
fn plain(value: &toml_edit::Value) -> Option<Value> {
    let mut value = value.clone();
    value.decor_mut().clear();
    let table: toml::Table = format!("v = {value}").parse().ok()?;
    table.get("v").and_then(Value::from_toml)
}
