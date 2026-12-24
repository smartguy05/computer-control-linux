//! The foreground turns begun before a Stop: what they still send arrives after
//! it (by another way than the Stop), and none of it is said, learnt or offered
//! again.

use crate::voice::{Now, Voice};
use cc_core::AgentEvent;
use cc_core::event::WorkerId;
use cc_core::workers::is_background;
use std::collections::HashSet;
use std::sync::Arc;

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

/// The background task that the tool output being handled promises, if any.
#[derive(Debug, Default)]
pub(super) struct Promised(Option<WorkerId>);

impl Promised {
    /// Follow every event, also a stopped turn's: a task whose promise was
    /// never said must not pass for the next turn's.
    pub fn by(&mut self, event: &AgentEvent) -> Option<WorkerId> {
        match event {
            AgentEvent::Handed { worker: 0, task } => self.0 = Some(*task),
            AgentEvent::ToolOutput { worker: 0, .. } => return self.0.take(),
            AgentEvent::Started { worker: 0, .. } => self.0 = None,
            _ => {}
        }
        None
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

    /// Of what is now done on his screen, whoever's event it is.
    pub fn on_his_screen(stops: u64) -> Self {
        Self {
            stops,
            foreground: true,
        }
    }

    /// The voice to say it with, if it still holds.
    pub fn still(self, voice: &Arc<Voice>) -> Option<Now> {
        if self.foreground {
            voice.unless_stopped_since(self.stops)
        } else {
            Some(voice.now())
        }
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

    /// The task goes with its own turn's output, never with a later one's.
    #[test]
    fn a_promise_is_its_own_turns() {
        let handed = AgentEvent::Handed {
            worker: 0,
            task: BACKGROUND_BASE,
        };
        let output = AgentEvent::ToolOutput {
            worker: 0,
            name: "schedule".into(),
            message: String::new(),
            files: vec![],
            confirm: Default::default(),
        };
        let mut p = Promised::default();
        assert_eq!(p.by(&handed), None);
        assert_eq!(p.by(&started(BACKGROUND_BASE)), None);
        assert_eq!(p.by(&output), Some(BACKGROUND_BASE));
        assert_eq!(p.by(&output), None);
        p.by(&handed);
        p.by(&started(0));
        assert_eq!(p.by(&output), None);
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
