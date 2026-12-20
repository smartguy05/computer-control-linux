//! TEMPORARY (red phase of C5): signatures of what moves here from `crates/app`,
//! so the tests that pin the new seams compile. Each item is replaced by the
//! moved module (`wiring.rs`, `background/`) and this file is deleted; nothing
//! here is meant to survive the phase.

use crate::UiEvent;
use crate::host::{BackHost, Notifier};
use cc_core::traits::AppLauncher;
use cc_tools::handoff::HandOffSink;
use std::path::PathBuf;
use std::sync::Arc;

/// Background tasks from the daemon's side (see `crates/app/src/background/`).
pub struct Hub {
    _pending: (),
}

impl Hub {
    /// `launcher` opens "show me" pages on the user's own screen; `notifier`
    /// carries hand-offs when the overlay has no cards (`cards` false).
    pub fn new(
        back: BackHost,
        launcher: Arc<dyn AppLauncher>,
        notifier: Option<Arc<dyn Notifier>>,
        ui: async_channel::Sender<UiEvent>,
        output_dir: PathBuf,
        cards: bool,
    ) -> Arc<Self> {
        let _ = (back, launcher, notifier, ui, output_dir, cards);
        todo!("C5: move background/ here")
    }

    /// For the `hand_off` tool: runs before the task's reply is sent.
    pub fn sink(self: &Arc<Self>) -> HandOffSink {
        todo!("C5: move Hub::sink")
    }

    /// A hand-off card's button.
    pub async fn card(self: &Arc<Self>, id: u64, button: &str) {
        let _ = (id, button);
        todo!("C5: move Hub::card")
    }
}
