//! What a background task downloaded, from the hub's side: whether its own
//! steps downloaded anything (only then is a file in his downloads folder
//! taken as its result: he keeps working while it runs, and his own
//! downloads are not its result), and the card that waits for a download's end
//! (`crate::transfers` hears of it).

use super::handoff::Task;
use cc_core::event::WorkerId;
use cc_core::transfer::{Kind, starts};
use cc_core::{Action, ActionKind, AgentEvent, StepPlan};
use cc_tools::handoff::HandOff;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// A hand-off and its task.
type Delivery = (HandOff, Option<Task>);

/// The current task's downloads.
#[derive(Default)]
pub struct TaskFiles {
    /// Its own steps downloaded or saved something.
    downloaded: AtomicBool,
    /// The hand-off whose event is still to be told.
    delivered: Mutex<Option<HandOff>>,
    /// Hand-offs whose card waits for their download.
    held: Mutex<HashMap<WorkerId, Delivery>>,
    /// The task on the back desk ended while a download went on.
    finished: AtomicBool,
}

impl TaskFiles {
    /// Follow a background task's event.
    pub fn note(&self, event: &AgentEvent) {
        match event {
            AgentEvent::Started { .. } => {
                self.downloaded.store(false, Ordering::SeqCst);
                // A new task runs on the back desk: not ended.
                self.finished.store(false, Ordering::SeqCst);
            }
            AgentEvent::Executed { action, .. } => self.note_step(action),
            // Only input steps are told as executed.
            AgentEvent::Planned { action, plan, .. }
                if action.action == ActionKind::Tool && *plan == StepPlan::Runs =>
            {
                self.note_step(action);
            }
            _ => {}
        }
    }

    fn note_step(&self, action: &Action) {
        if starts(action).is_some_and(|s| s.kind == Kind::Download) {
            self.downloaded.store(true, Ordering::SeqCst);
        }
    }

    /// Whether the task's own steps downloaded or saved something.
    pub fn downloaded(&self) -> bool {
        self.downloaded.load(Ordering::SeqCst)
    }

    /// The running task hands off `h`; events before it may still be on
    /// their way.
    pub fn deliver(&self, h: HandOff) {
        *self.delivered.lock().unwrap() = Some(h);
    }

    /// Take what was handed off.
    pub fn delivered(&self) -> Option<HandOff> {
        self.delivered.lock().unwrap().take()
    }

    /// The card of `worker`'s hand-off waits for its download.
    pub fn hold(&self, worker: WorkerId, h: HandOff, task: Option<Task>) {
        self.held.lock().unwrap().insert(worker, (h, task));
    }

    /// `worker`'s download is over: the hand-off that waited for it.
    pub fn release(&self, worker: WorkerId) -> Option<Delivery> {
        self.held.lock().unwrap().remove(&worker)
    }

    /// The task ended while a download goes on, whose end lets the desk go.
    pub fn finish(&self) {
        self.finished.store(true, Ordering::SeqCst);
    }

    /// Whether the task on the back desk ended meanwhile; asked once.
    pub fn take_finished(&self) -> bool {
        self.finished.swap(false, Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::workers::BACKGROUND_BASE;

    #[test]
    fn a_new_task_starts_with_nothing_downloaded() {
        let t = TaskFiles::default();
        let worker = BACKGROUND_BASE;
        let json = r#"{"action":"click","x":0.5,"y":0.5,"message":"Download it"}"#;
        t.note(&AgentEvent::Executed {
            worker,
            action: serde_json::from_str(json).unwrap(),
        });
        assert!(t.downloaded());
        t.hold(worker, HandOff::default(), None);
        t.finish();
        let prompt = "x".into();
        t.note(&AgentEvent::Started { worker, prompt });
        assert!(!t.downloaded());
        assert!(!t.take_finished(), "the new task still runs");
        // The card of the task before it still waits for its own download.
        assert!(t.release(BACKGROUND_BASE + 1).is_none());
        assert!(t.release(worker).is_some() && t.release(worker).is_none());
    }
}
