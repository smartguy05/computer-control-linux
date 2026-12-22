//! The form both settings windows drive: sections and entries with their
//! current values, pending edits, validation, what is dirty, Save, Revert and
//! "back to default" per entry, the profile switch and the keys.
//!
//! All behaviour is here (tested in `tests/settings_form*.rs`); a window only
//! renders [`Form::sections`] and passes the user's input to [`Form::edit`].
//! Nothing here can approve a step or reach the model.

mod build;
mod save;
mod view;

pub use view::{ChoiceView, ENVIRONMENT, EntryView, KeyPending, KeyView, ProfileView, SectionView};

/// The window's button that drops every pending change (both windows use
/// this name, so a message that names it is right).
pub const UNDO_ALL: &str = "Undo all changes";

use super::edit::{self, Edit};
use super::read::{Reading, read};
use super::{DeviceKind, Entry, Keys, Kind, Secret, Value, entries, entry, key_name};
use crate::config::Profile;
use crate::error::Result;
use jiff::Timestamp;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The user's input for one entry.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// A switch turned on or off.
    Switch(bool),
    /// The option at this index of [`EntryView::choices`] (choices and devices).
    Choice(usize),
    /// Typed text: a number, text, a chord, a path or a device name.
    Text(String),
    /// A list's items.
    List(Vec<String>),
}

/// What Save did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Nothing was changed: nothing written, nothing stored.
    Nothing,
    /// Written (and keys stored or removed).
    Saved {
        /// A change needs the assistant restarted to take effect.
        restart: bool,
        /// The old file, kept.
        backup: Option<PathBuf>,
        /// Keys that could not be stored or removed (their names).
        unsaved_keys: Vec<&'static str>,
    },
    /// Nothing was written: why, in plain words.
    Refused(String),
}

impl Outcome {
    /// One plain sentence for the window to show.
    pub fn message(&self) -> String {
        match self {
            Self::Nothing => "Nothing to save: no setting was changed.".into(),
            Self::Refused(why) => format!("Not saved: {}.", why.trim_end_matches('.')),
            Self::Saved {
                restart,
                unsaved_keys,
                ..
            } => {
                let mut text = String::from("Saved.");
                if !unsaved_keys.is_empty() {
                    let labels: Vec<&str> = unsaved_keys
                        .iter()
                        .map(|n| key_name(n).map(|k| k.label).unwrap_or(n))
                        .collect();
                    text.push_str(&format!(
                        " These could not be stored, so try them again: {}.",
                        labels.join(", ")
                    ));
                }
                if *restart {
                    text.push_str(" The new settings need the assistant to restart.");
                }
                text
            }
        }
    }
}

/// A key's pending change.
#[derive(Clone)]
enum KeyChange {
    Replace(Secret),
    Remove,
}

/// The settings window's state.
pub struct Form {
    /// The file's text as read (`None`: there was no file).
    text: Option<String>,
    /// What the file says now.
    base: Reading,
    /// What it will say after Save: `base` with the pending edits.
    now: Reading,
    /// Pending edits by entry, in the order they were first made.
    pending: Vec<(&'static str, Edit)>,
    /// A pending profile choice.
    profile: Option<Option<Profile>>,
    /// Typed text that does not fit, by entry: (the text, why).
    typed: HashMap<&'static str, (String, String)>,
    devices: HashMap<DeviceKind, Vec<String>>,
    advanced: bool,
    search: String,
    /// Which offered keys are stored (never their values).
    stored: Vec<(&'static str, bool)>,
    /// Which offered keys the environment sets.
    environment: Vec<&'static str>,
    keys: Vec<(&'static str, KeyChange)>,
}

impl std::fmt::Debug for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Form")
    }
}

impl Form {
    /// A form over the config file's text (`None`: no file yet); `keys` says
    /// which keys are stored (never their values).
    pub fn new(text: Option<&str>, keys: &dyn Keys) -> Result<Form> {
        let base = read(text)?;
        Ok(Form {
            text: text.map(str::to_string),
            now: base.clone(),
            base,
            pending: Vec::new(),
            profile: None,
            typed: HashMap::new(),
            devices: HashMap::new(),
            advanced: false,
            search: String::new(),
            stored: Vec::new(),
            environment: Vec::new(),
            keys: Vec::new(),
        }
        .with_keys_from(keys))
    }

    /// Which keys are stored and which the environment sets, as `keys` says now.
    fn with_keys_from(mut self, keys: &dyn Keys) -> Form {
        self.read_keys(keys);
        self
    }

    fn read_keys(&mut self, keys: &dyn Keys) {
        self.stored = super::KEYS
            .iter()
            .map(|k| (k.name, keys.stored(k.name)))
            .collect();
        self.environment = super::KEYS
            .iter()
            .filter(|k| keys.in_environment(k.name))
            .map(|k| k.name)
            .collect();
    }

    /// [`Form::new`] over the file at `path` (missing: no file yet).
    pub fn load(path: &Path, keys: &dyn Keys) -> Result<Form> {
        match std::fs::read_to_string(path) {
            Ok(text) => Form::new(Some(&text), keys),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Form::new(None, keys),
            Err(e) => Err(e.into()),
        }
    }

    /// The sections to show: basic entries only unless [`Form::set_advanced`]
    /// (a search finds advanced ones too), only matches while a search is set;
    /// empty sections left out.
    pub fn sections(&self) -> Vec<SectionView> {
        build::sections(self)
    }

    /// One entry, whatever is filtered.
    pub fn entry(&self, key: &str) -> Option<EntryView> {
        entry(key).map(|e| build::entry(self, e))
    }

    /// Show advanced entries too.
    pub fn set_advanced(&mut self, on: bool) {
        self.advanced = on;
    }

    /// Whether advanced entries are shown.
    pub fn advanced(&self) -> bool {
        self.advanced
    }

    /// Show only entries whose label, help or section title has these words
    /// (case ignored); blank shows all.
    pub fn set_search(&mut self, text: &str) {
        self.search = text.trim().to_lowercase();
    }

    /// The user changed an entry. Invalid input is kept as typed with a
    /// problem; the value stays as it was.
    pub fn edit(&mut self, key: &str, input: Input) {
        let Some(e) = entry(key) else { return };
        let (value, typed) = match build::value_of(self, e, input) {
            Some(v) => v,
            None => return,
        };
        match value.and_then(|v| e.check(&v).map(|()| v)) {
            Ok(v) => {
                self.typed.remove(e.key);
                self.put(e.key, Edit::set(e.key, v));
            }
            Err(why) => {
                self.typed.insert(e.key, (typed, why));
            }
        }
    }

    /// Back to the profile's value or the default (the file's line goes on Save).
    pub fn to_default(&mut self, key: &str) {
        if let Some(e) = entry(key) {
            self.typed.remove(e.key);
            self.put(e.key, Edit::remove(e.key));
        }
    }

    /// Drop the pending change of one entry.
    pub fn revert_entry(&mut self, key: &str) {
        self.typed.remove(key);
        self.pending.retain(|(k, _)| *k != key);
        self.refresh();
    }

    /// Drop every pending change (entries, profile and keys).
    pub fn revert(&mut self) {
        self.typed.clear();
        self.pending.clear();
        self.profile = None;
        self.keys.clear();
        self.refresh();
    }

    /// Anything pending.
    pub fn is_dirty(&self) -> bool {
        self.profile_dirty() || !self.keys.is_empty() || !self.dirty_keys().is_empty()
    }

    /// The keys of the changed entries, in the window's order.
    pub fn dirty_keys(&self) -> Vec<&'static str> {
        entries()
            .iter()
            .filter(|e| build::dirty(self, e))
            .map(|e| e.key)
            .collect()
    }

    /// The profile switch.
    pub fn profile(&self) -> ProfileView {
        build::profile(self)
    }

    /// Choose a profile or none (pending until Save).
    pub fn set_profile(&mut self, profile: Option<Profile>) {
        self.profile = (profile != self.base.profile).then_some(profile);
        self.refresh();
    }

    /// The device names the platform found (cc-audio's list on Linux).
    pub fn set_devices(&mut self, kind: DeviceKind, names: Vec<String>) {
        self.devices.insert(kind, names);
    }

    /// Every key, stored or not.
    pub fn keys(&self) -> Vec<KeyView> {
        build::keys(self)
    }

    /// Replace key `name` with `value` on Save (only the keys the window offers).
    pub fn replace_key(&mut self, name: &str, value: Secret) {
        self.put_key(name, KeyChange::Replace(value));
    }

    /// Remove key `name` on Save.
    pub fn remove_key(&mut self, name: &str) {
        self.put_key(name, KeyChange::Remove);
    }

    /// Write the pending changes to `path` and the keys to `keys`; afterwards
    /// the form shows the saved values and nothing is pending (unless refused).
    pub fn save(&mut self, path: &Path, keys: &dyn Keys, now: Timestamp) -> Outcome {
        save::save(self, path, keys, now)
    }

    fn put(&mut self, key: &'static str, edit: Edit) {
        match self.pending.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = edit,
            None => self.pending.push((key, edit)),
        }
        self.refresh();
    }

    fn put_key(&mut self, name: &str, change: KeyChange) {
        let Some(k) = key_name(name) else { return };
        self.keys.retain(|(n, _)| *n != k.name);
        self.keys.push((k.name, change));
    }

    fn profile_dirty(&self) -> bool {
        self.profile.is_some_and(|p| p != self.base.profile)
    }

    /// Every pending edit, the profile first.
    fn edits(&self) -> Vec<Edit> {
        let mut out: Vec<Edit> = self.profile.map(Edit::Profile).into_iter().collect();
        out.extend(self.pending.iter().map(|(_, e)| e.clone()));
        out
    }

    /// Work out [`Form::now`] again after a change.
    fn refresh(&mut self) {
        let edits = self.edits();
        self.now = edit::edited(self.text.as_deref(), &edits)
            .and_then(|t| read(Some(&t)))
            .unwrap_or_else(|_| self.base.clone());
    }
}

/// The text a value shows in a box for `entry`.
fn shown(entry: &Entry, value: &Value) -> String {
    match entry.kind {
        Kind::Switch => String::new(),
        _ => value.text(),
    }
}
