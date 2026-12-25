//! How far the event fan-out is: a question or a card comes from the
//! assistant's own task, past the fan-out, and must not overtake what that
//! still has to say of the work before it ("I'll … and tell you when it's
//! ready.", the step's "Opening your email.") or the end of the turn before.
//!
//! Whoever asks waits for the events that were sent before ([`Told::so_far`]):
//! its step's `Planned` is one of them. Nothing is compared, so the same step
//! planned again waits like any other.

use cc_core::event::{AgentEvent, WorkerId};
use cc_core::workers::is_background;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

/// The longest a question to the assistant he waits for is held back.
pub const FOREGROUND: Duration = Duration::from_secs(2);
/// The same for a background step, whose card is up and which waits for him
/// anyway: starting the back desk can hold the events up for a while.
pub const BACKGROUND: Duration = Duration::from_secs(30);

/// Where those who ask wait. Clones share it.
#[derive(Clone)]
pub struct Told(UnboundedSender<oneshot::Sender<()>>);

/// The fan-out's side: it takes its events through [`Telling::next`].
pub struct Telling {
    asked: UnboundedReceiver<oneshot::Sender<()>>,
    /// Who waits, each until this many events were told.
    waiting: Vec<(u64, oneshot::Sender<()>)>,
    /// Events taken so far.
    taken: u64,
}

/// Both sides, for one channel of events.
pub fn telling() -> (Told, Telling) {
    let (tx, asked) = unbounded_channel();
    let telling = Telling {
        asked,
        waiting: Vec::new(),
        taken: 0,
    };
    (Told(tx), telling)
}

impl Told {
    /// Wait until every event sent before this was told; `worker` asks. At
    /// once when nobody tells events any more.
    pub async fn so_far(&self, worker: WorkerId) {
        let longest = if is_background(worker) {
            BACKGROUND
        } else {
            FOREGROUND
        };
        let (tx, told) = oneshot::channel();
        if self.0.send(tx).is_ok() && tokio::time::timeout(longest, told).await.is_err() {
            tracing::warn!("a question is asked before the events of its step were told");
        }
    }
}

impl Telling {
    /// The next of `events`, always the same channel. Asking for it says that
    /// all there is to say of the one before was handed to the voice and the UI.
    pub async fn next(&mut self, events: &mut UnboundedReceiver<AgentEvent>) -> Option<AgentEvent> {
        loop {
            for (_, waits) in self.waiting.extract_if(.., |(due, _)| *due <= self.taken) {
                let _ = waits.send(());
            }
            tokio::select! {
                biased;
                Some(waits) = self.asked.recv() => {
                    // What was sent before it asked was taken or is still here.
                    self.waiting.push((self.taken + events.len() as u64, waits));
                }
                event = events.recv() => {
                    self.taken += u64::from(event.is_some());
                    return event;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::{Action, StepPlan};

    fn planned() -> AgentEvent {
        AgentEvent::Planned {
            worker: 0,
            action: Action::done("Send it"),
            at: None,
            plan: StepPlan::Asked,
        }
    }

    /// He skipped the step and the model plans the same one again: the first
    /// one's having been told is not the second's.
    #[tokio::test]
    async fn the_same_step_again_waits_for_its_own_telling() {
        let (told, mut telling) = telling();
        let (tx, mut events) = unbounded_channel();
        tx.send(planned()).unwrap();
        telling.next(&mut events).await;
        tx.send(AgentEvent::Finished { worker: 0 }).unwrap();
        tx.send(planned()).unwrap();
        let asks = tokio::spawn(async move { told.so_far(0).await });
        tokio::task::yield_now().await;
        for _ in 0..2 {
            telling.next(&mut events).await;
            tokio::task::yield_now().await;
            assert!(!asks.is_finished(), "that one is only being told");
        }
        let _idle = tokio::spawn(async move { telling.next(&mut events).await });
        let soon = tokio::time::timeout(FOREGROUND / 2, asks).await;
        assert!(soon.is_ok(), "both were told");
        drop(tx);
    }

    /// Asked while the fan-out has nothing to do, or is gone.
    #[tokio::test]
    async fn nothing_to_tell_is_no_wait() {
        let (told, mut telling) = telling();
        let (_tx, mut events) = unbounded_channel();
        let idle = tokio::spawn(async move { telling.next(&mut events).await });
        let soon = tokio::time::timeout(FOREGROUND / 2, told.so_far(0));
        assert!(soon.await.is_ok());
        idle.abort();
        let _ = idle.await;
        let soon = tokio::time::timeout(FOREGROUND / 2, told.so_far(0));
        assert!(soon.await.is_ok());
    }
}
