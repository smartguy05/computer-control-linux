//! Why the screen cannot be seen or used right now (the computer is locked, a
//! permission prompt is up), and how to tell from an error.
//!
//! A desktop says so with [`CoreError::ScreenUnavailable`]. The Windows desktop
//! said it before that variant existed with `CoreError::Desktop` texts that start
//! with [`LEGACY_LOCKED`] or [`LEGACY_SECURE_DESKTOP`]; [`ScreenBlock::of_error`]
//! and [`ScreenBlock::in_message`] treat those the same until it switches.
//! Hidden apps (`CoreError::Hidden`) and ordinary capture failures are not this.

use crate::CoreError;

/// The prefix of the Windows desktop's lock refusal (`CoreError::Desktop`).
pub const LEGACY_LOCKED: &str = "locked:";
/// The prefix of the Windows desktop's secure-desktop refusal (a UAC prompt,
/// Ctrl+Alt+Del).
pub const LEGACY_SECURE_DESKTOP: &str = "secure desktop:";

/// Why the screen cannot be seen or used right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScreenBlock {
    /// The computer is locked: only the user's password opens it.
    Locked,
    /// The system is asking for permission (a UAC prompt): that needs a helper.
    PermissionPrompt,
    /// Something else the desktop is sure of.
    Other,
}

impl ScreenBlock {
    /// Why, in a few plain words: "the computer is locked".
    pub fn plain(self) -> &'static str {
        todo!("C8: the plain words for {self:?}")
    }

    /// The line the model's user message carries for a step without a picture:
    /// "The screen cannot be seen right now: the computer is locked."
    pub fn note(self) -> String {
        todo!("C8: the user-message note for {self:?}")
    }

    /// What is said when a turn ends because of this: what the user must do.
    pub fn spoken(self) -> &'static str {
        todo!("C8: the spoken line for {self:?}")
    }

    /// The block `error` reports: [`CoreError::ScreenUnavailable`], or a legacy
    /// `CoreError::Desktop` text with one of the prefixes above. `None` for
    /// anything else (hidden apps and ordinary capture errors included).
    pub fn of_error(error: &CoreError) -> Option<Self> {
        let _ = error;
        todo!("C8: classify an error")
    }

    /// The block in an error's text, as `AgentEvent::Error` carries it (what
    /// `CoreError::to_string` gives for the errors [`of_error`](Self::of_error)
    /// knows). `None` for any other text.
    pub fn in_message(message: &str) -> Option<Self> {
        let _ = message;
        todo!("C8: classify an error message")
    }
}

impl std::fmt::Display for ScreenBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.plain())
    }
}

#[cfg(test)]
#[path = "screen_block_tests.rs"]
mod tests;
