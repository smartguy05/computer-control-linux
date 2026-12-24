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

pub mod approve;
pub mod background;
pub mod confirm;
pub mod host;
pub mod memory;
mod messages;
pub mod narrate;
pub mod note;
pub mod overlay;
pub mod peek;
pub mod privacy;
pub mod probe;
pub mod report;
pub mod schedule;
pub mod secrets;
pub mod session;
pub mod settings;
#[cfg(test)]
mod testlog;
pub mod timing;
pub mod transfers;
pub mod voice;
pub mod wiring;

pub use messages::{ConfirmId, StopSource, UiCommand, UiEvent, VoiceState};

pub use background::Hub;
pub use host::{BackDeskLife, BackHost, Host, Notifier};
pub use overlay::{OverlayCaps, OverlayLink, OverlaySink};
pub use peek::{PeekControl, PeekFrame, PeekInput, PeekLink, PeekSource};
pub use report::{About, ReportHost};
pub use secrets::{NoSecrets, Secrets};
pub use session::{Channels, Request, Shell};
pub use transfers::TransferHost;
pub use wiring::{Parts, ask_once, back_desk_wanted};
