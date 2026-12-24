//! The way from a turn to the background, as the session opens it: for what he
//! asked for there, and for what the assistant chooses it for by itself.

use crate::background::Hub;
use crate::confirm::UiConfirmer;
use crate::voice::Voice;
use cc_core::workers::{BackgroundDoor, Coordinator};
use std::sync::Arc;
use std::time::Duration;

/// Open `door` to `coordinator`; for the assistant's own choice too with
/// `by_context`. A task he took back or had stopped ends with its open question
/// in `cards`, and nothing it still had to say comes after (`voice`).
pub(super) fn connect(
    door: &BackgroundDoor,
    coordinator: &Arc<Coordinator>,
    hub: Option<&Arc<Hub>>,
    cards: &Arc<UiConfirmer>,
    voice: &Arc<Voice>,
    by_context: bool,
) {
    let count = |hub: Option<&Arc<Hub>>, ms| {
        let hub = hub.map(Arc::downgrade);
        move || {
            if let Some(hub) = hub.as_ref().and_then(|h| h.upgrade()) {
                hub.refresh_count(Duration::from_millis(ms));
            }
        }
    };
    // One that waits its turn counts on the pill's chip already.
    let (c, queued) = (Arc::downgrade(coordinator), count(hub, 50));
    door.connect(Arc::new(move |request, consent| {
        let handed = c.upgrade()?.start_background(request, consent);
        queued();
        handed
    }));
    let Some(hub) = hub else {
        return;
    };
    let (c, listed) = (Arc::downgrade(coordinator), Arc::downgrade(coordinator));
    let (desk, waits) = (Arc::downgrade(hub), Arc::downgrade(hub));
    let (v, left) = (Arc::downgrade(voice), count(Some(hub), 100));
    door.connect_tasks(
        Arc::new(move || {
            let mut all = listed
                .upgrade()
                .map_or_else(Vec::new, |c| c.background_tasks());
            // One that only waits for its download goes on too.
            all.extend(waits.upgrade().map_or_else(Vec::new, |hub| hub.waits()));
            all
        }),
        Arc::new(move |worker| {
            // As the interceptor's stops: a line of the task is said before
            // this, or not at all.
            let voice = v.upgrade();
            let _deciding = voice.as_ref().map(|v| v.deciding());
            let stopped = c.upgrade().is_some_and(|c| c.stop_background_task(worker))
                || desk.upgrade().is_some_and(|hub| hub.stop_wait(worker));
            left();
            stopped
        }),
    );
    let (waiting, ended) = (cards.clone(), count(Some(hub), 100));
    coordinator.on_withdrawn(Arc::new(move || {
        waiting.stop_background();
        ended();
    }));
    if !by_context {
        return;
    }
    let (c, queued) = (Arc::downgrade(coordinator), count(Some(hub), 50));
    let (h, waiting) = (Arc::downgrade(hub), cards.clone());
    door.connect_chosen(Arc::new(move |request, consent| {
        // Behind a step that waits for his answer it might never run, and on a
        // back desk that did not start it cannot.
        if waiting.background_waiting() || h.upgrade()?.back.life.could_not_start() {
            return None;
        }
        let handed = c.upgrade()?.start_chosen(request, consent);
        queued();
        handed
    }));
}
