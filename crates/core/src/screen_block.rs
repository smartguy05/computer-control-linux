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
        match self {
            Self::Locked => "the computer is locked",
            Self::PermissionPrompt => "the computer is asking for permission",
            Self::Other => "the screen is not available",
        }
    }

    /// The line the model's user message carries for a step without a picture:
    /// "The screen cannot be seen right now: the computer is locked."
    pub fn note(self) -> String {
        format!("The screen cannot be seen right now: {}.", self.plain())
    }

    /// What is said when a turn ends because of this: what the user must do.
    pub fn spoken(self) -> &'static str {
        match self {
            Self::Locked => {
                "The computer is locked, so I can't see the screen. Unlock it and ask me again."
            }
            // SPEC §6.3. Only the Windows desktop reports a permission prompt.
            Self::PermissionPrompt => "Windows is asking for permission. That needs a helper.",
            Self::Other => "I can't see the screen right now. Try again in a moment.",
        }
    }

    /// Every reason, for matching an error's text.
    const ALL: [Self; 3] = [Self::Locked, Self::PermissionPrompt, Self::Other];

    /// The reason a legacy `CoreError::Desktop` text gives.
    fn of_legacy(text: &str) -> Option<Self> {
        if text.starts_with(LEGACY_LOCKED) {
            Some(Self::Locked)
        } else if text.starts_with(LEGACY_SECURE_DESKTOP) {
            Some(Self::PermissionPrompt)
        } else {
            None
        }
    }

    /// The block `error` reports: [`CoreError::ScreenUnavailable`], or a legacy
    /// `CoreError::Desktop` text with one of the prefixes above. `None` for
    /// anything else (hidden apps and ordinary capture errors included).
    pub fn of_error(error: &CoreError) -> Option<Self> {
        match error {
            CoreError::ScreenUnavailable { reason, .. } => Some(*reason),
            CoreError::Desktop(text) => Self::of_legacy(text),
            _ => None,
        }
    }

    /// The block in an error's text, as `AgentEvent::Error` carries it (what
    /// `CoreError::to_string` gives for the errors [`of_error`](Self::of_error)
    /// knows). `None` for any other text.
    pub fn in_message(message: &str) -> Option<Self> {
        let unavailable = Self::ALL.into_iter().find(|reason| {
            CoreError::screen_unavailable(*reason, "").to_string() == message.trim_end()
        });
        unavailable.or_else(|| {
            let desktop = CoreError::Desktop(String::new()).to_string();
            Self::of_legacy(message.strip_prefix(&desktop)?)
        })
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
