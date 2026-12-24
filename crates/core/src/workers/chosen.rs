//! The tasks the assistant chose the background for by itself
//! (`background.by_context`): his own request, on the back desk or not at all,
//! and back to his screen when he says so ("no, do it here").

use super::queue::Background;
use super::{Coordinator, Handed};
use crate::action::risk::Consent;
use crate::event::WorkerId;
use crate::session::Carried;
use std::sync::atomic::Ordering;

/// The chosen tasks that have not ended, oldest first.
#[derive(Default)]
pub(super) struct Chosen {
    open: Vec<(WorkerId, Carried)>,
    /// Brought to his screen before they began; the queue still holds them.
    taken: Vec<WorkerId>,
}

impl Chosen {
    pub(super) fn add(&mut self, id: WorkerId, task: Carried) {
        self.open.push((id, task));
    }

    /// `id` has ended; whether it was a chosen one.
    pub(super) fn end(&mut self, id: WorkerId) -> bool {
        let before = self.open.len();
        self.open.retain(|(w, _)| *w != id);
        self.open.len() < before
    }

    /// Whether `id` was brought to his screen before it began (said once).
    pub(super) fn was_taken(&mut self, id: WorkerId) -> bool {
        let before = self.taken.len();
        self.taken.retain(|w| *w != id);
        self.taken.len() < before
    }
}

impl Background {
    /// Take the newest chosen task off the back desk: stopped when it runs,
    /// dropped when it waits.
    fn take_chosen(&self) -> Option<Carried> {
        let mut chosen = self.chosen.lock().unwrap();
        let (id, task) = chosen.open.pop()?;
        if self.current.load(Ordering::SeqCst) == id {
            self.cancel.cancel();
        } else {
            chosen.taken.push(id);
            self.pending.fetch_sub(1, Ordering::SeqCst);
        }
        Some(task)
    }

    /// Every task was stopped: none can be brought to his screen any more.
    pub(super) fn forget_chosen(&self) {
        self.chosen.lock().unwrap().open.clear();
    }
}

impl Coordinator {
    /// Start `request`, his own words, on the back desk because the assistant
    /// chose it by context. `None` without a back desk: never an assistant
    /// beside him, which would take his screen.
    pub fn start_chosen(&self, request: &str, consent: Consent) -> Option<Handed> {
        let b = self.background.as_ref()?;
        let waits = self.background_pending() > 0;
        let worker = b.submit_chosen(request.trim().to_string(), consent);
        Some(Handed { worker, waits })
    }

    /// Whether the task running on the back desk is the one
    /// [`bring_here`](Self::bring_here) would take: a step of it that waits for
    /// his approval ends with it.
    pub fn runs_newest_chosen(&self) -> bool {
        self.background.as_ref().is_some_and(|b| {
            let chosen = b.chosen.lock().unwrap();
            let newest = chosen.open.last().map(|(id, _)| *id);
            newest == Some(b.current.load(Ordering::SeqCst))
        })
    }

    /// "No, do it here" / "on my screen" while the task the assistant chose the
    /// background for has not ended: that task alone is cancelled (also when it
    /// still waits its turn) and its request, with `said` after it, runs as a
    /// new primary turn, never routed again. False, and nothing done, for any
    /// other words or without such a task.
    pub fn bring_here(&self, said: &str) -> bool {
        if !super::asked::brings_here(said) {
            return false;
        }
        let Some(task) = self.background.as_ref().and_then(Background::take_chosen) else {
            return false;
        };
        self.queue_moved(task, said);
        true
    }
}
