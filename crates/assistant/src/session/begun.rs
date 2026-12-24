//! The foreground turns begun before a Stop: what they still send arrives after
//! it (by another way than the Stop), and none of it is said, learnt or offered
//! again.

use crate::voice::Voice;
use cc_core::AgentEvent;
use cc_core::event::WorkerId;
use cc_core::workers::is_background;
use std::collections::HashSet;

/// Follows the agents' events beside the voice's Stops (`Voice::stops`).
#[derive(Debug, Default)]
pub(super) struct Begun {
    stops: u64,
    running: HashSet<WorkerId>,
    stopped: HashSet<WorkerId>,
}

impl Begun {
    /// Whether `event`, handled after `stops` Stops, is a stopped turn's (its
    /// end too). A turn begun after the Stop is a new one.
    pub fn is_stopped(&mut self, event: &AgentEvent, stops: u64) -> bool {
        if stops != self.stops {
            self.stops = stops;
            self.stopped.extend(self.running.drain());
        }
        let worker = event.worker();
        if is_background(worker) {
            return false;
        }
        match event {
            AgentEvent::Started { .. } => {
                self.stopped.remove(&worker);
                self.running.insert(worker);
                false
            }
            AgentEvent::Finished { .. } => {
                self.running.remove(&worker);
                self.stopped.remove(&worker)
            }
            _ => self.stopped.contains(&worker),
        }
    }
}

/// A line about to be said for a turn: not once he stopped since it was
/// decided. Background work's lines are its own (`Voice::stop` ends what is
/// said, not the task).
#[derive(Debug, Clone, Copy)]
pub(super) struct Decided {
    stops: u64,
    foreground: bool,
}

impl Decided {
    pub fn now(event: &AgentEvent, stops: u64) -> Self {
        Self {
            stops,
            foreground: !is_background(event.worker()),
        }
    }

    pub fn holds(self, voice: &Voice) -> bool {
        !self.foreground || voice.stops() == self.stops
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::workers::BACKGROUND_BASE;

    fn started(worker: WorkerId) -> AgentEvent {
        AgentEvent::Started {
            worker,
            prompt: "x".into(),
        }
    }
    fn reply(worker: WorkerId) -> AgentEvent {
        AgentEvent::Reply {
            worker,
            text: "It is sunny.".into(),
        }
    }

    /// The reply was sent just before the Stop and is handled just after it.
    #[test]
    fn a_reply_that_comes_after_the_stop_is_the_stopped_turns() {
        let mut b = Begun::default();
        assert!(!b.is_stopped(&started(0), 0));
        assert!(!b.is_stopped(&started(1), 0));
        assert!(!b.is_stopped(&started(BACKGROUND_BASE), 0));
        assert!(!b.is_stopped(&reply(0), 0));
        assert!(b.is_stopped(&reply(0), 1));
        assert!(b.is_stopped(&reply(1), 1));
        assert!(!b.is_stopped(&reply(BACKGROUND_BASE), 1), "it goes on");
        assert!(b.is_stopped(&AgentEvent::Finished { worker: 0 }, 1));
        // The next request is heard as ever.
        assert!(!b.is_stopped(&started(0), 1));
        assert!(!b.is_stopped(&reply(0), 1));
        assert!(!b.is_stopped(&AgentEvent::Finished { worker: 0 }, 1));
    }
}
