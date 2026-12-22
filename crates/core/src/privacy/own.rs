//! The assistant's own windows (the panel and the settings window).
//!
//! The model must never use them: input on them is refused whenever the
//! window list can be had ([`check_point`], [`check_keys`]). While a private
//! window is open (the settings window, which lists the hidden apps and the
//! safety switches), the app's own windows also count as a hidden app that no
//! allowance uncovers, so a screenshot blurs them and, without a window list,
//! no screenshot is taken at all ([`Policy::private_window`]).

use super::{Policy, Window};
use crate::error::Result;
use std::sync::Arc;
use std::time::Instant;

/// The refusal for input on one of the assistant's own windows (a stable
/// prefix, as the Windows guard's `ccwin window:`).
pub const OWN_WINDOW: &str = "own window: that is the assistant's own window, which it may not use";

/// How much the desktop must know before an input action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListNeed {
    /// Nothing is hidden and the own app is not named: no window list.
    None,
    /// Ask for the window list to keep input off the own windows; carry on
    /// without one (no overlay extension) as before.
    Try,
    /// Without the window list, refuse (hidden apps marked, or a private
    /// window open).
    Must,
}

/// While it lives, the app's own windows are hidden ([`Policy::private_window`]).
pub struct PrivateWindow {
    _policy: Arc<Policy>,
}

impl Policy {
    /// Name the app's own windows (`dev.cclinux.Assistant`, the panel's GTK
    /// application id, as the shell reports it).
    pub fn with_own_app(self, app: &str) -> Self {
        let _ = app;
        todo!("settings: Policy::with_own_app")
    }

    /// Whether `app` is the app's own (normalized as [`super::normalize`]).
    pub fn is_own(&self, app: &str) -> bool {
        let _ = app;
        todo!("settings: Policy::is_own")
    }

    /// A private window opened: until the guard is dropped the own app is
    /// hidden whatever is allowed, and [`Policy::is_active`] is true.
    pub fn private_window(self: &Arc<Self>) -> PrivateWindow {
        todo!("settings: Policy::private_window")
    }

    /// What an input action needs to know first.
    pub fn input_needs_list(&self) -> ListNeed {
        todo!("settings: Policy::input_needs_list")
    }
}

/// Refuse pointer input at desktop point (`x`, `y`): on a hidden app
/// ([`crate::CoreError::Hidden`]) or on the top-most window there when it is the
/// own app ([`OWN_WINDOW`]). `windows` are top-most first.
pub fn check_point(
    windows: &[Window],
    policy: &Policy,
    x: f64,
    y: f64,
    now: Instant,
) -> Result<()> {
    let _ = (windows, policy, x, y, now);
    todo!("settings: privacy::check_point")
}

/// Refuse typing and keys while a hidden app or the own app has the keyboard.
pub fn check_keys(windows: &[Window], policy: &Policy, now: Instant) -> Result<()> {
    let _ = (windows, policy, now);
    todo!("settings: privacy::check_keys")
}
