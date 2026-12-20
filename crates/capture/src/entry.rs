//! How a `type` action's text gets into the focused app.
//!
//! STUB (phase C2, TDD red): replaced by the file moved from cc-desktop.

use cc_core::action::keys::Chord;

/// Longest plain text that is still typed key by key.
pub const TYPE_MAX: usize = 60;

/// How to enter a piece of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Type,
    Paste,
    Lines,
}

pub fn plan_entry(_text: &str, _can_paste: bool) -> Entry {
    todo!("moved from cc-desktop")
}

pub fn normalize(_text: &str) -> String {
    todo!("moved from cc-desktop")
}

pub fn is_terminal(_app_id: &str) -> bool {
    todo!("moved from cc-desktop")
}

pub fn paste_chord(_terminal: bool) -> Chord {
    todo!("moved from cc-desktop")
}
