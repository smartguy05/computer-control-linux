//! The overlay from the assistant's side: every [`UiEvent`] goes through
//! [`forward`], which turns it into [`OverlaySink`] calls (when an overlay is
//! connected) and passes what the panel wants on to the panel.

mod sink;

pub use sink::{OverlayCaps, OverlaySink};

use crate::UiEvent;
use std::sync::Arc;

/// Forward `events` to the overlay (if any) and to `panel` until `events`
/// closes, then close `panel`. With an overlay, confirmations, reviews and the
/// hidden-apps list go only to it; without one everything goes to the panel.
/// A failed overlay call is logged and does not stop the forwarding.
pub async fn forward(
    overlay: Option<Arc<dyn OverlaySink>>,
    caps: OverlayCaps,
    events: async_channel::Receiver<UiEvent>,
    panel: async_channel::Sender<UiEvent>,
) {
    let _ = (overlay, caps, events, panel);
    todo!("C5: move overlay/bridge/ here and drive the sink with Bridge::map")
}
