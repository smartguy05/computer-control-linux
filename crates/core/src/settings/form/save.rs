//! Save: refuse what does not fit, write the file through
//! [`crate::settings::write::save`], then store or remove the keys.

use super::{Form, KeyChange, Outcome};
use crate::CoreError;
use crate::settings::edit::apply;
use crate::settings::read::read;
use crate::settings::write::{Written, save as write};
use crate::settings::{Applies, Keys, entries, entry, key_name};
use jiff::Timestamp;
use std::path::Path;

/// A refusal's words without the error type's prefix.
fn plain(e: CoreError) -> String {
    match e {
        CoreError::Config(why) => why,
        other => other.to_string(),
    }
}

pub(super) fn save(f: &mut Form, path: &Path, keys: &dyn Keys, now: Timestamp) -> Outcome {
    // Typed text that does not fit: nothing is written until it is fixed.
    if let Some(why) = entries()
        .iter()
        .find_map(|e| f.typed.get(e.key).map(|(_, why)| why.clone()))
    {
        return Outcome::Refused(why);
    }
    for (name, change) in &f.keys {
        if let KeyChange::Replace(secret) = change
            && secret.is_blank()
        {
            let label = key_name(name).map(|k| k.label).unwrap_or(name);
            return Outcome::Refused(format!(
                "the {label} is empty: paste the whole key, or press Revert"
            ));
        }
    }
    let restart_entries = f.profile_dirty()
        || f.dirty_keys()
            .iter()
            .any(|k| entry(k).is_some_and(|e| e.applies == Applies::Restart));
    let edits = f.edits();
    let mut backup = None;
    let mut written = false;
    let mut new_text = f.text.clone();
    if !edits.is_empty() {
        let text = match apply(f.text.as_deref(), &edits) {
            Ok(t) => t,
            Err(e) => return Outcome::Refused(plain(e)),
        };
        let unchanged = text == f.text.as_deref().unwrap_or("");
        if !unchanged {
            match write(path, f.text.as_deref(), &text, now) {
                Ok(Written::Saved { backup: b }) => {
                    backup = b;
                    written = true;
                }
                Ok(Written::Unchanged) => {}
                Err(e) => return Outcome::Refused(plain(e)),
            }
            new_text = Some(text);
        }
    }
    let mut unsaved_keys = Vec::new();
    let mut keys_changed = false;
    for (name, change) in std::mem::take(&mut f.keys) {
        // The error is never shown: it could hold more than a name.
        let done = match &change {
            KeyChange::Replace(secret) => keys.replace(name, secret),
            KeyChange::Remove => keys.remove(name),
        };
        match done {
            Ok(()) => {
                keys_changed = true;
                if let Some(slot) = f.stored.iter_mut().find(|(n, _)| *n == name) {
                    slot.1 = matches!(change, KeyChange::Replace(_));
                }
            }
            Err(_) => {
                tracing::warn!("settings: the {name} key could not be changed");
                unsaved_keys.push(name);
            }
        }
    }
    if !written && !keys_changed && unsaved_keys.is_empty() {
        f.pending.clear();
        f.profile = None;
        f.refresh();
        return Outcome::Nothing;
    }
    if written && let Some(text) = &new_text {
        if let Ok(reading) = read(Some(text)) {
            f.base = reading;
        }
        f.text = new_text;
    }
    f.pending.clear();
    f.profile = None;
    f.refresh();
    Outcome::Saved {
        restart: (written && restart_entries) || keys_changed,
        backup,
        unsaved_keys,
    }
}
