//! cc-desktop: GNOME/Wayland implementation of [`cc_core::traits::Desktop`].
//!
//! * Screenshots: XDG **Screenshot** portal (non-interactive).
//! * Input: XDG **RemoteDesktop** portal + a **ScreenCast** stream (needed for
//!   absolute pointer motion). The consent dialog appears once; its restore token is
//!   saved under `~/.local/share/cclinux/` so later runs reconnect silently.
//! * Hotkey: XDG **GlobalShortcuts** portal (GNOME 48+).
//! * Apps: `.desktop` entries, launched with `gio launch`.
//!
//! See `docs/WAYLAND.md` for the details and gotchas.

pub mod apps;
pub mod backdesk;
pub mod capture;
pub mod display;
pub mod files;
pub mod folders;
pub mod input;
pub mod portal;
pub mod shell;
mod wayland;

// Moved to cc-capture (shared with the Windows desktop crate); kept here at the old paths.
pub use cc_capture::{geometry, layout};

pub use wayland::{WaylandDesktop, WaylandOptions};
