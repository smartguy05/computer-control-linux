//! The overlay from the assistant's side: every [`UiEvent`] goes through
//! [`forward`], which turns it into [`OverlaySink`] calls (when an overlay is
//! connected) and passes what the panel wants on to the panel.
//!
//! [`Bridge::map`] is the pure, tested mapping from events to [`Call`]s;
//! [`apply`] makes one call on the sink.

mod background;
mod bridge;
mod link;
mod sink;

pub use background::{background_status, background_words, stopped_status};
pub use bridge::{Bridge, Call, REVIEW_BUTTONS};
pub use link::{Connected, OverlayLink, forward_linked};
pub use sink::{OverlayCaps, OverlaySink};

use crate::UiEvent;
use std::sync::Arc;

/// Make `call` on `overlay`.
pub async fn apply(overlay: &dyn OverlaySink, call: Call) -> cc_core::Result<()> {
    match call {
        Call::State(s) => overlay.set_state(s).await,
        Call::Caption(role, text) => overlay.caption(role, &text).await,
        Call::Highlight(x, y, w, h, label) => overlay.highlight(x, y, w, h, &label).await,
        Call::Pointer(x, y) => overlay.pointer(x, y).await,
        Call::Clear => overlay.clear_annotations().await,
        Call::Review(id, title, detail, secs) => overlay.review(id, &title, &detail, secs).await,
        Call::Ask(id, title, detail) => overlay.ask(id, &title, &detail).await,
        Call::Dismiss(id) => overlay.dismiss(id).await,
        Call::ShowEntry => overlay.show_entry().await,
        Call::Card(id, title, detail, buttons) => overlay.card(id, &title, &detail, &buttons).await,
        Call::Background(n, text) => overlay.set_background_text(n, &text).await,
        Call::Annotate(shapes) => overlay.annotate(&shapes).await,
        Call::Image(id, path, title) => overlay.show_image(id, &path, &title).await,
        Call::Privacy(json) => overlay.set_privacy(&json).await,
    }
}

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
    let mut bridge = Bridge::new(caps);
    while let Ok(event) = events.recv().await {
        let to_panel = match &overlay {
            Some(o) => {
                for call in bridge.map(&event) {
                    if let Err(e) = apply(o.as_ref(), call).await {
                        tracing::debug!("overlay call failed: {e}");
                    }
                }
                Bridge::panel_wants(&event)
            }
            None => true,
        };
        if to_panel && panel.send(event).await.is_err() {
            break;
        }
    }
    panel.close();
}
