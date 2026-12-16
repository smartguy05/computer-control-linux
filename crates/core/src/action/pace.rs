//! How fast actions run. Slower paces give the user time to follow along.

use crate::action::{Action, ActionKind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Execution pace, chosen in settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    Responsive,
    #[default]
    Standard,
    /// Pauses before each input so the user can watch the pointer.
    Guided,
}

impl Pace {
    /// Wait before sending input.
    pub fn before_input(self) -> Duration {
        match self {
            Self::Guided => Duration::from_millis(750),
            _ => Duration::ZERO,
        }
    }

    /// Wait after an action before taking the next screenshot, so the UI can settle.
    pub fn settle(self, action: &Action) -> Duration {
        let typing = action.action == ActionKind::Type;
        Duration::from_millis(match (self, typing) {
            (Self::Responsive, true) => 100,
            (Self::Responsive, false) => 200,
            (Self::Standard, true) => 160,
            (Self::Standard, false) => 440,
            (Self::Guided, _) => 800,
        })
    }
}
