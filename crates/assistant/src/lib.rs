//! cc-assistant: the platform-neutral assistant behind `cclinux` (and a Windows
//! binary): the UI messages, voice, narration, confirmation, memory learning,
//! the schedule runner, background tasks, the overlay mapping and the wiring of
//! model, tools and agents.
//!
//! The platform comes in from the binary: a [`host::Host`] (desktop, back desk,
//! the tools' platform, [`Secrets`], the privacy policy) and an
//! [`overlay::OverlaySink`]. This crate depends on no platform crate (no
//! cc-desktop, cc-ui, GTK, D-Bus or keyring) and builds on Windows;
//! `tests/portable.rs` keeps it that way.

pub mod host;
pub mod overlay;
pub mod peek;
pub mod secrets;

mod pending;

// TEMPORARY (red phase of C5): `messages.rs` moves here from cc-ui, which then
// re-exports these.
pub use cc_ui::{ConfirmId, UiCommand, UiEvent, VoiceState};

pub use host::{BackDeskLife, BackHost, Host, Notifier};
pub use overlay::{OverlayCaps, OverlaySink};
pub use peek::{PeekControl, PeekFrame, PeekInput, PeekLink, PeekSource};
pub use pending::{Hub, Parts, ask_once, back_desk_wanted};
pub use secrets::{NoSecrets, Secrets};
