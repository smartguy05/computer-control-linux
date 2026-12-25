//! cc-ui: GTK4 floating panel and tray icon.
//!
//! The UI owns no logic: it renders [`UiEvent`]s and emits [`UiCommand`]s. The app
//! crate wires those to the coordinator, voice loop and confirmer. GTK runs on the
//! main thread; everything else runs on Tokio worker threads. The message types
//! live in `cc-assistant` (shared with other platforms) and are re-exported here.

pub mod panel;
pub mod peek;
pub mod settings;
pub mod tray;

pub use cc_assistant::{ConfirmId, StopSource, UiCommand, UiEvent, VoiceState};
pub use panel::run;
pub use peek::{PeekControl, PeekFrame, PeekInput, PeekLink};
