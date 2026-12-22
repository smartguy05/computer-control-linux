//! The form both settings windows drive: sections and entries with their
//! current values, pending edits, validation, what is dirty, Save, Revert and
//! "back to default" per entry, the profile switch and the keys.
//!
//! All behaviour is here (tested in `tests/settings_form*.rs`); a window only
//! renders [`Form::sections`] and passes the user's input to [`Form::edit`].
//! Nothing here can approve a step or reach the model.

mod view;

pub use view::{ChoiceView, EntryView, KeyPending, KeyView, ProfileView, SectionView};

use super::{DeviceKind, Keys, Secret};
use crate::config::Profile;
use crate::error::Result;
use jiff::Timestamp;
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
        todo!("settings: Outcome::message")
    }
}

/// The settings window's state.
pub struct Form {
    _todo: (),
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
        let _ = (text, keys);
        todo!("settings: Form::new")
    }

    /// [`Form::new`] over the file at `path` (missing: no file yet).
    pub fn load(path: &Path, keys: &dyn Keys) -> Result<Form> {
        let _ = (path, keys);
        todo!("settings: Form::load")
    }

    /// The sections to show: basic entries only unless [`Form::set_advanced`],
    /// only matches while a search is set; empty sections left out.
    pub fn sections(&self) -> Vec<SectionView> {
        todo!("settings: Form::sections")
    }

    /// One entry, whatever is filtered.
    pub fn entry(&self, key: &str) -> Option<EntryView> {
        let _ = key;
        todo!("settings: Form::entry")
    }

    /// Show advanced entries too.
    pub fn set_advanced(&mut self, on: bool) {
        let _ = on;
        todo!("settings: Form::set_advanced")
    }

    /// Show only entries whose label, help or section title has these words
    /// (case ignored); blank shows all.
    pub fn set_search(&mut self, text: &str) {
        let _ = text;
        todo!("settings: Form::set_search")
    }

    /// The user changed an entry. Invalid input is kept as typed with a
    /// problem; the value stays as it was.
    pub fn edit(&mut self, key: &str, input: Input) {
        let _ = (key, input);
        todo!("settings: Form::edit")
    }

    /// Back to the profile's value or the default (the file's line goes on Save).
    pub fn to_default(&mut self, key: &str) {
        let _ = key;
        todo!("settings: Form::to_default")
    }

    /// Drop the pending change of one entry.
    pub fn revert_entry(&mut self, key: &str) {
        let _ = key;
        todo!("settings: Form::revert_entry")
    }

    /// Drop every pending change (entries, profile and keys).
    pub fn revert(&mut self) {
        todo!("settings: Form::revert")
    }

    /// Anything pending.
    pub fn is_dirty(&self) -> bool {
        todo!("settings: Form::is_dirty")
    }

    /// The keys of the changed entries, in the window's order.
    pub fn dirty_keys(&self) -> Vec<&'static str> {
        todo!("settings: Form::dirty_keys")
    }

    /// The profile switch.
    pub fn profile(&self) -> ProfileView {
        todo!("settings: Form::profile")
    }

    /// Choose a profile or none (pending until Save).
    pub fn set_profile(&mut self, profile: Option<Profile>) {
        let _ = profile;
        todo!("settings: Form::set_profile")
    }

    /// The device names the platform found (cc-audio's list on Linux).
    pub fn set_devices(&mut self, kind: DeviceKind, names: Vec<String>) {
        let _ = (kind, names);
        todo!("settings: Form::set_devices")
    }

    /// Every key, stored or not.
    pub fn keys(&self) -> Vec<KeyView> {
        todo!("settings: Form::keys")
    }

    /// Replace key `name` with `value` on Save.
    pub fn replace_key(&mut self, name: &str, value: Secret) {
        let _ = (name, value);
        todo!("settings: Form::replace_key")
    }

    /// Remove key `name` on Save.
    pub fn remove_key(&mut self, name: &str) {
        let _ = name;
        todo!("settings: Form::remove_key")
    }

    /// Write the pending changes to `path` and the keys to `keys`; afterwards
    /// the form shows the saved values and nothing is pending (unless refused).
    pub fn save(&mut self, path: &Path, keys: &dyn Keys, now: Timestamp) -> Outcome {
        let _ = (path, keys, now);
        todo!("settings: Form::save")
    }
}
