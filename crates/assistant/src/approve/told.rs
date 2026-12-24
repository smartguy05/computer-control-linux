//! Which step each assistant is at, as far as its events were told to him: a
//! question goes to the voice from the assistant's own task, past the event
//! fan-out, and must not overtake what the fan-out still says of that work
//! ("I'll … and tell you when it's ready.", the step's "Opening your email.").

use cc_core::Action;
use cc_core::event::{AgentEvent, WorkerId};
use cc_core::workers::{BACKGROUND_BASE, is_background};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

/// The longest a question to the assistant he waits for is held back.
pub const FOREGROUND: Duration = Duration::from_secs(2);
/// The same for a background step, whose card is up and which waits for him
/// anyway: starting the back desk can hold the events up for a while.
pub const BACKGROUND: Duration = Duration::from_secs(30);

/// Clones share it.
#[derive(Clone)]
pub struct Told(Arc<watch::Sender<HashMap<WorkerId, Action>>>);

impl Default for Told {
    fn default() -> Self {
        Self(Arc::new(watch::channel(HashMap::new()).0))
    }
}

/// Background tasks run one at a time: they are one here.
fn key(worker: WorkerId) -> WorkerId {
    if is_background(worker) {
        BACKGROUND_BASE
    } else {
        worker
    }
}

impl Told {
    /// All there is to say of `event` was handed to the voice.
    pub fn note(&self, event: &AgentEvent) {
        if let AgentEvent::Planned { worker, action, .. } = event {
            self.0.send_modify(|steps| {
                steps.insert(key(*worker), action.clone());
            });
        }
    }

    /// Wait until `worker`'s step `action`, and so all before it, was told.
    pub async fn step(&self, worker: WorkerId, action: &Action) {
        let longest = if is_background(worker) {
            BACKGROUND
        } else {
            FOREGROUND
        };
        let mut steps = self.0.subscribe();
        let told = steps.wait_for(|s| s.get(&key(worker)) == Some(action));
        if tokio::time::timeout(longest, told).await.is_err() {
            tracing::warn!("a question is asked before the events of its step were told");
        }
    }
}
