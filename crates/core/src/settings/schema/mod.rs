//! The settings description: every user-facing config key as an [`Entry`]
//! (its section, a plain label and one sentence of help, its [`Kind`], whether
//! it is basic or advanced, whether a change needs a restart, and a safety
//! note for the keys that weaken a protection).
//!
//! Every key of [`crate::config::Config`] is either an entry or on
//! [`NOT_SHOWN`] with the reason (`tests/settings_schema.rs` fails otherwise),
//! so a key added later cannot be forgotten.

mod check;
mod entries;
mod hidden;

pub(crate) use check::decimal;
pub use hidden::{NOT_SHOWN, NotShown};

/// A group of entries: one table of the config file, with a plain title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Section {
    Model,
    Voice,
    Control,
    Ui,
    Background,
    Memory,
    Schedule,
    Image,
    Privacy,
    Report,
}

impl Section {
    /// In the order the window shows them.
    pub const ALL: [Section; 10] = [
        Section::Control,
        Section::Voice,
        Section::Ui,
        Section::Privacy,
        Section::Memory,
        Section::Model,
        Section::Schedule,
        Section::Background,
        Section::Image,
        Section::Report,
    ];

    /// The config file's table (`"voice"`).
    pub fn table(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Voice => "voice",
            Self::Control => "control",
            Self::Ui => "ui",
            Self::Background => "background",
            Self::Memory => "memory",
            Self::Schedule => "schedule",
            Self::Image => "image",
            Self::Privacy => "privacy",
            Self::Report => "report",
        }
    }

    /// The section whose table is `table`.
    pub fn of_table(table: &str) -> Option<Section> {
        Self::ALL.into_iter().find(|s| s.table() == table)
    }

    /// Its title in plain words ("Talking and listening").
    pub fn title(self) -> &'static str {
        match self {
            Self::Control => "What the assistant may do",
            Self::Voice => "Talking and listening",
            Self::Ui => "Keys and cards",
            Self::Privacy => "Hidden apps",
            Self::Memory => "What it remembers",
            Self::Model => "The AI service",
            Self::Schedule => "Reminders",
            Self::Background => "Background tasks",
            Self::Image => "Pictures",
            Self::Report => "Problem reports",
        }
    }
}

/// Shown at once, or only with the window's "Advanced" switch on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Basic,
    Advanced,
}

/// When a saved change takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applies {
    /// The running assistant must be restarted.
    Restart,
    /// At once, without a restart (safe to change mid-session).
    Now,
}

/// A choice's value as the config file writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Literal {
    /// A word: `"risky"` (written in quotes).
    Word(&'static str),
    /// `true` / `false` (`voice.turn_check`).
    Bool(bool),
}

impl Literal {
    /// The value the form holds for it.
    pub fn value(self) -> super::Value {
        match self {
            Self::Word(w) => super::Value::Text(w.to_string()),
            Self::Bool(b) => super::Value::Bool(b),
        }
    }
}

/// One option of a [`Kind::Choice`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub value: Literal,
    /// Plain words ("Ask before every step").
    pub label: &'static str,
}

/// What a number counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    None,
    Milliseconds,
    Seconds,
    Minutes,
    Pixels,
    Characters,
    Steps,
    Times,
    Tokens,
    Percent,
}

impl Unit {
    /// Shown beside the number in plain words; empty for [`Unit::None`].
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Milliseconds => "milliseconds (1000 is one second)",
            Self::Seconds => "seconds",
            Self::Minutes => "minutes",
            Self::Pixels => "pixels",
            Self::Characters => "characters",
            Self::Steps => "steps",
            Self::Times => "times",
            Self::Tokens => "pieces of text",
            Self::Percent => "percent",
        }
    }
}

/// Which device list a [`Kind::Device`] takes its choices from (the platform
/// supplies the names: cc-audio's device list on Linux).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Microphone,
    Speaker,
}

/// What kind of control an entry is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// On / off.
    Switch,
    /// One of these options.
    Choice(&'static [Choice]),
    /// A whole number.
    Whole {
        min: i64,
        max: i64,
        step: i64,
        unit: Unit,
    },
    /// A decimal number.
    Decimal {
        min: f64,
        max: f64,
        step: f64,
        unit: Unit,
    },
    /// Short text (blank allowed).
    Text,
    /// A list of text, one per line (hidden apps).
    List,
    /// A key or key chord (`<Super><Alt>space`, `Scroll_Lock`; blank = none).
    Chord,
    /// A device name; blank = the system's default.
    Device(DeviceKind),
    /// A file or program path.
    Path,
}

/// One user-facing config key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    /// Dotted, as the file nests it: `"voice.silence_ms"`.
    pub key: &'static str,
    /// Plain words, no key names ("Pause that ends what you say").
    pub label: &'static str,
    /// One sentence.
    pub help: &'static str,
    pub kind: Kind,
    pub level: Level,
    pub applies: Applies,
    /// Shown beside it when the key weakens a protection or sends data away.
    pub safety: Option<&'static str>,
}

impl Entry {
    /// The table part of [`Entry::key`] (`"voice"`).
    pub fn table(&self) -> &'static str {
        self.key.split_once('.').map(|(t, _)| t).unwrap_or("")
    }

    /// The key inside its table (`"silence_ms"`).
    pub fn name(&self) -> &'static str {
        self.key.split_once('.').map(|(_, k)| k).unwrap_or(self.key)
    }

    /// The section it is shown in.
    pub fn section(&self) -> Section {
        Section::of_table(self.table()).expect("every entry's table is a section")
    }

    /// `value` checked against the kind (type, range, one of the choices): a
    /// plain sentence naming the label when it does not fit.
    pub fn check(&self, value: &super::Value) -> Result<(), String> {
        check::check(self, value)
    }
}

/// Every entry, in the order the window shows them within a section.
pub fn entries() -> &'static [Entry] {
    entries::all()
}

/// The entry for a dotted key.
pub fn entry(key: &str) -> Option<&'static Entry> {
    entries().iter().find(|e| e.key == key)
}
