//! The settings window's shared half: what every user-facing config key is
//! ([`schema`]), what is in effect and where it comes from ([`read`]), the
//! config file's careful edits ([`edit`], [`write`]), the keys ([`keys`]:
//! never read into a window), the form both windows render ([`form`]) and how a
//! saved change reaches the running assistant ([`apply`]).
//!
//! Everything here is pure or plain file I/O: the Linux (GTK) and Windows
//! (Win32) windows only render a [`form::Form`] and feed it the user's input.
//!
//! Safety: nothing in this module is reachable by the model. No tool, action or
//! prompt path names it ([`guard`] also keeps the `open` tool away from the
//! config folder); only the user's own click, the tray, the panel's button and
//! the `settings` command open the window.

pub mod apply;
pub mod edit;
pub mod form;
pub mod guard;
pub mod keys;
pub mod read;
pub mod schema;
pub mod value;
pub mod write;

pub use apply::{Apply, Busy};
pub use edit::Edit;
pub use form::{EntryView, Form, Input, Outcome, SectionView};
pub use keys::{KEYS, KeyName, Keys, Secret, key_name};
pub use read::{Current, Reading, Source};
pub use schema::{
    Applies, Choice, DeviceKind, Entry, Kind, Level, Literal, NOT_SHOWN, NotShown, Section, Unit,
    entries, entry,
};
pub use value::Value;
pub use write::Written;
