//! An overlay that may come and go while the assistant runs (GNOME turns its
//! extensions off on the lock screen; the shell restarts; at login it is not
//! there yet). The binary tells an [`OverlayLink`] when its overlay is there;
//! [`forward_linked`] sends it everything it should show each time.

use super::{Bridge, Call, OverlayCaps, OverlaySink, apply};
use crate::UiEvent;
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::watch;

/// The overlay there is now, and what it can show.
pub type Connected = (Arc<dyn OverlaySink>, OverlayCaps);

/// Shared between the binary (which connects it), the forwarding and the
/// session. Clones share the connection.
#[derive(Clone)]
pub struct OverlayLink(watch::Sender<Option<Connected>>);

impl Default for OverlayLink {
    fn default() -> Self {
        Self(watch::channel(None).0)
    }
}

impl OverlayLink {
    /// An overlay is there (also a new one in place of the last: it shows
    /// nothing yet).
    pub fn connect(&self, sink: Arc<dyn OverlaySink>, caps: OverlayCaps) {
        self.0.send_replace(Some((sink, caps)));
    }

    /// It went away.
    pub fn disconnect(&self) {
        self.0.send_replace(None);
    }

    pub fn current(&self) -> Option<Connected> {
        self.0.borrow().clone()
    }

    /// Told of every connect and disconnect from now on.
    pub fn changes(&self) -> watch::Receiver<Option<Connected>> {
        self.0.subscribe()
    }
}

/// [`forward`](super::forward) for an overlay that comes and goes. Each time
/// one connects it gets `Bridge::snapshot` at once, before any later event.
/// While there is none, everything goes to `panel`, also the questions the
/// overlay had up as it went, and what the overlay would show is still followed.
/// Where one is `expected` (it is installed) or there was one, a review shown
/// only by the panel has no countdown (the screen is locked, most likely: nobody
/// may be looking, so no step runs by itself). Returns as `events` closes, then closes `panel`.
pub async fn forward_linked(
    link: OverlayLink,
    events: async_channel::Receiver<UiEvent>,
    panel: async_channel::Sender<UiEvent>,
    expected: bool,
) {
    let mut bridge = Bridge::default();
    let mut changes = link.changes();
    // The one that is there already is a change too.
    changes.mark_changed();
    let mut there: Option<Arc<dyn OverlaySink>> = None;
    let mut had_one = expected;
    // The questions the panel was given: never twice.
    let mut asked = HashSet::new();
    loop {
        let event = tokio::select! {
            biased;
            // Never closed: `link` is held here.
            _ = changes.changed() => {
                let now = changes.borrow_and_update().clone();
                there = now.map(|(sink, caps)| {
                    bridge.set_caps(caps);
                    sink
                });
                had_one |= there.is_some();
                if let Some(o) = &there {
                    send(o, bridge.snapshot()).await;
                } else {
                    for (id, question) in bridge.questions() {
                        if asked.insert(id) {
                            // A closed panel ends the loop at the next event.
                            let _ = panel.send(question.clone()).await;
                        }
                    }
                }
                continue;
            }
            event = events.recv() => event,
        };
        let Ok(mut event) = event else { break };
        let calls = bridge.map(&event);
        let to_panel = match &there {
            Some(o) => {
                send(o, calls).await;
                Bridge::panel_wants(&event)
            }
            None => true,
        };
        if let (true, UiEvent::Review { seconds, .. }) = (had_one, &mut event) {
            *seconds = 0;
        }
        match &event {
            UiEvent::Confirm { id, .. } | UiEvent::Review { id, .. } if to_panel => {
                asked.insert(*id);
            }
            UiEvent::DismissCard(id) => {
                asked.remove(id);
            }
            _ => {}
        }
        if to_panel && panel.send(event).await.is_err() {
            break;
        }
    }
    panel.close();
}

/// Make `calls` on `overlay`; a failed one is logged and does not stop the rest.
async fn send(overlay: &Arc<dyn OverlaySink>, calls: Vec<Call>) {
    for call in calls {
        if let Err(e) = apply(overlay.as_ref(), call).await {
            tracing::debug!("overlay call failed: {e}");
        }
    }
}
