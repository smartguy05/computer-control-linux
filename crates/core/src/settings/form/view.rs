//! What a window renders: sections, entries, keys and the profile, each with
//! everything a control needs (its value as text, choices, the accessible name
//! and description, the problem to show).

use crate::config::Profile;
use crate::settings::{Entry, Section, Source, Value};

/// One option of a choice or device list as shown.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceView {
    /// Plain words; a device's own name; "System default" for a blank device.
    pub label: String,
    /// The value it stands for.
    pub value: Value,
    pub selected: bool,
}

/// One entry as the window shows it now.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryView {
    pub entry: &'static Entry,
    /// The pending value if there is one, else the value in effect.
    pub value: Value,
    /// What a text box shows: the value, or what was typed when it was not
    /// valid. A list is one item per line.
    pub text: String,
    /// Where the shown value comes from (for a pending "back to default":
    /// the profile or the default).
    pub source: Source,
    /// Changed and not saved.
    pub dirty: bool,
    /// Why the typed value (or the file's text) does not count, in plain words.
    pub problem: Option<String>,
    /// The options for choices and devices (empty for other kinds).
    pub choices: Vec<ChoiceView>,
    /// For screen readers: the label.
    pub accessible_name: String,
    /// For screen readers: the help, then the safety note when there is one.
    pub description: String,
}

/// One section with the entries shown in it.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionView {
    pub section: Section,
    pub title: &'static str,
    pub entries: Vec<EntryView>,
}

/// What is pending for a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPending {
    Replace,
    Remove,
}

/// One key: never its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyView {
    pub name: &'static str,
    pub label: &'static str,
    /// "Stored" or "Not stored", in words a window shows as they are.
    pub state: &'static str,
    pub stored: bool,
    pub pending: Option<KeyPending>,
}

/// The profile switch.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileView {
    /// The profile chosen (pending if changed).
    pub profile: Option<Profile>,
    pub dirty: bool,
    /// Plain words: what the profile is for.
    pub help: &'static str,
    /// The entries whose shown value the profile supplies now (the file does
    /// not set them), with that value.
    pub supplies: Vec<(&'static Entry, Value)>,
}
