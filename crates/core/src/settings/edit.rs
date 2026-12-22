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
//! - [`Edit::Profile`] puts `profile = "<name>"` first, above every table, or
//!   removes it, and touches nothing else;
//! - the result is parsed and every edited value checked against its entry
//!   before it is returned: a bad edit is refused with a plain message naming
//!   the setting, and an existing file that is not TOML is refused as it is.
//!
//! The same edits over their own result give the same text.

use super::Value;
use crate::config::Profile;
use crate::error::Result;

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
    let _ = (existing, edits);
    todo!("settings: edit::apply")
}
