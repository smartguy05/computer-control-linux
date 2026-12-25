//! The assistant's own windows (the panel and the settings window).
//!
//! The model must never use them: input on them is refused whenever the
//! window list can be had ([`check_point`], [`check_keys`]). While a private
//! window is open (the settings window, which lists the hidden apps and the
//! safety switches), the app's own windows also count as a hidden app that no
//! allowance uncovers, so a screenshot blurs them and, without a window list,
//! no screenshot is taken at all ([`Policy::private_window`]).
//!
//! The settings window may be open in another process (`cclinux settings`
//! with no assistant running, then the assistant started; or a one-shot
//! `cclinux ask` while the assistant's window is open): every policy that
//! screenshots for a model asks [`Policy::with_open_elsewhere`]'s probe too
//! (on Linux: whether the settings window's lock file is held).

use super::{Policy, Window, normalize, regions};
use crate::error::{CoreError, Result};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// What the overlay extension calls the pill, the cards and the image cards in
/// the window list (`own.js`, `NAME`): the app's own, though no windows.
pub const OVERLAY_NAME: &str = "Assistant overlay";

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

/// Whether a private window of any process is open now (a cheap check: it
/// runs for every screenshot and input action).
pub type OpenElsewhere = Arc<dyn Fn() -> bool + Send + Sync>;

/// While it lives, the app's own windows are hidden ([`Policy::private_window`]).
pub struct PrivateWindow {
    policy: Arc<Policy>,
}

impl Drop for PrivateWindow {
    fn drop(&mut self) {
        self.policy.private.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Policy {
    /// Name the app's own windows (`dev.cclinux.Assistant`, the panel's GTK
    /// application id, as the shell reports it).
    pub fn with_own_app(mut self, app: &str) -> Self {
        self.own = normalize(app);
        self
    }

    /// Whether `app` is the app's own (normalized as [`super::normalize`]).
    pub fn is_own(&self, app: &str) -> bool {
        !self.own.is_empty() && normalize(app) == self.own
    }

    /// Whether `w` is a part of the overlay (the pill, a card). It takes input,
    /// and is no window: it is never blurred, and what is under it shows through.
    pub fn is_overlay(&self, w: &Window) -> bool {
        self.is_own(&w.app) && w.name == OVERLAY_NAME
    }

    /// Also count a private window that another process has open (`open`
    /// says whether one is).
    pub fn with_open_elsewhere(mut self, open: OpenElsewhere) -> Self {
        self.elsewhere = Some(open);
        self
    }

    /// Whether a private window is open now, in this process or another.
    pub(super) fn private_open(&self) -> bool {
        self.private.load(Ordering::SeqCst) > 0
            || self.elsewhere.as_ref().is_some_and(|open| open())
    }

    /// A private window is open and no app is hidden: what makes the policy
    /// active is that window alone (the refusal then says to close it).
    pub fn only_private_open(&self) -> bool {
        self.private_open() && self.sensitive().is_empty()
    }

    /// A private window opened: until the guard is dropped the own app is
    /// hidden whatever is allowed, and [`Policy::is_active`] is true.
    pub fn private_window(self: &Arc<Self>) -> PrivateWindow {
        self.private.fetch_add(1, Ordering::SeqCst);
        PrivateWindow {
            policy: self.clone(),
        }
    }

    /// What an input action needs to know first.
    pub fn input_needs_list(&self) -> ListNeed {
        if self.is_active() {
            ListNeed::Must
        } else if !self.own.is_empty() {
            ListNeed::Try
        } else {
            ListNeed::None
        }
    }
}

/// Refuse pointer input at desktop point (`x`, `y`): on a hidden app
/// ([`crate::CoreError::Hidden`]) or on the top-most window there when it is the
/// own app ([`OWN_WINDOW`]), or on the overlay, whatever is under it. `windows`
/// are top-most first.
pub fn check_point(
    windows: &[Window],
    policy: &Policy,
    x: f64,
    y: f64,
    now: Instant,
) -> Result<()> {
    let top = windows.iter().find(|w| w.area.contains(x, y));
    if top.is_some_and(|w| policy.is_overlay(w)) {
        return Err(CoreError::Desktop(OWN_WINDOW.into()));
    }
    let hidden = regions::hidden(windows, policy, now);
    if let Some(name) = regions::blocks(x, y, &hidden) {
        return Err(CoreError::Hidden(name.to_string()));
    }
    match top {
        Some(w) if policy.is_own(&w.app) => Err(CoreError::Desktop(OWN_WINDOW.into())),
        _ => Ok(()),
    }
}

/// Refuse typing and keys while a hidden app or the own app has the keyboard.
pub fn check_keys(windows: &[Window], policy: &Policy, now: Instant) -> Result<()> {
    // The open text box takes the keys from the window that has the focus.
    if windows.iter().any(|w| w.focused && policy.is_overlay(w)) {
        return Err(CoreError::Desktop(OWN_WINDOW.into()));
    }
    if let Some(name) = regions::focused_hidden(windows, policy, now) {
        return Err(CoreError::Hidden(name));
    }
    match windows.iter().find(|w| w.focused) {
        Some(w) if policy.is_own(&w.app) => Err(CoreError::Desktop(OWN_WINDOW.into())),
        _ => Ok(()),
    }
}
