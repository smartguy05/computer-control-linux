//! The tasks the assistant chose the background for by itself
//! (`background.by_context`): his own request, on the back desk or not at all,
//! back to his screen when he says so ("no, do it here"), and gone when he
//! wants none of it ("never mind").
//!
//! His words are about such a task only while its "I'll … and tell you when
//! it's ready." is the last thing between him and the assistant, or while a
//! step of it asks him ([`Coordinator::chosen_heard`]). "Here" said to anything
//! else is an answer to that, and a task runs on.

use super::queue::Background;
use super::{Coordinator, Handed};
use crate::action::risk::Consent;
use crate::event::WorkerId;
use crate::session::Carried;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// How long after a task began his words may still be about it: its line, the
/// follow-up window after that, and what he says in it.
const HEARD_FOR: Duration = Duration::from_secs(60);

/// What passed between him and the primary assistant. Clones share it.
#[derive(Clone, Default)]
pub(super) struct Talk {
    /// The requests queued for it so far.
    requests: Arc<AtomicU64>,
    /// Its last turn ended by asking him something.
    asks: Arc<AtomicBool>,
}

impl Talk {
    pub(super) fn requested(&self) {
        self.requests.fetch_add(1, Ordering::SeqCst);
    }

    pub(super) fn answered(&self, asks: bool) {
        self.asks.store(asks, Ordering::SeqCst);
    }

    fn requests(&self) -> u64 {
        self.requests.load(Ordering::SeqCst)
    }
}

/// Run when a chosen task is taken back while it runs.
type Withdrawn = Arc<dyn Fn() + Send + Sync>;

struct Open {
    id: WorkerId,
    task: Carried,
    began: Instant,
    /// The primary requests there had been when it began.
    requests: u64,
    /// He was told after a Stop that it still runs.
    told: bool,
}

/// The chosen tasks that have not ended, oldest first.
#[derive(Default)]
pub(super) struct Chosen {
    open: Vec<Open>,
    /// Taken back before they began; the queue still holds them.
    waiting: Vec<WorkerId>,
    /// Taken back while they ran: what they opened is of no use to him.
    withdrawn: Vec<WorkerId>,
    on_withdrawn: Option<Withdrawn>,
    /// The last one that ended without a result.
    failed: Option<(WorkerId, Carried)>,
}

impl Chosen {
    fn add(&mut self, id: WorkerId, task: Carried, requests: u64) {
        self.open.push(Open {
            id,
            task,
            began: Instant::now(),
            requests,
            told: false,
        });
    }

    fn remove(&mut self, id: WorkerId) -> Option<Carried> {
        let at = self.open.iter().position(|o| o.id == id)?;
        Some(self.open.remove(at).task)
    }

    /// `id` has ended, with a result or not; whether it was a chosen one.
    pub(super) fn end(&mut self, id: WorkerId, ok: bool) -> bool {
        let ended = self.remove(id);
        let chosen = ended.is_some();
        if !ok {
            self.failed = ended.map(|task| (id, task));
        }
        chosen
    }

    /// Whether `id` was taken back before it began (said once).
    pub(super) fn was_taken(&mut self, id: WorkerId) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|w| *w != id);
        self.waiting.len() < before
    }
}

impl Background {
    /// Queue his own `request`, for which the assistant chose the background,
    /// after `requests` primary ones.
    fn submit_chosen(&self, request: String, consent: Consent, requests: u64) -> WorkerId {
        let task = Carried {
            text: request.clone(),
            consent,
        };
        self.submit_noting(request, consent, |id| {
            // Before it is sent: it may end at once.
            self.chosen.lock().unwrap().add(id, task, requests);
        })
    }

    /// Take `id` off the back desk: stopped when it runs, dropped when it waits.
    fn take(&self, id: WorkerId) -> Option<Carried> {
        let mut chosen = self.chosen.lock().unwrap();
        let task = chosen.remove(id)?;
        if self.current.load(Ordering::SeqCst) == id {
            chosen.withdrawn.push(id);
            self.cancel.cancel();
            let told = chosen.on_withdrawn.clone();
            drop(chosen);
            if let Some(told) = told {
                told();
            }
        } else {
            chosen.waiting.push(id);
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
        let requests = self.talk.requests();
        let worker = b.submit_chosen(request.trim().to_string(), consent, requests);
        Some(Handed { worker, waits })
    }

    /// Run `f` when a chosen task is taken back while it runs: a step of it that
    /// waits for his answer ends with it.
    pub fn on_withdrawn(&self, f: Arc<dyn Fn() + Send + Sync>) {
        if let Some(b) = &self.background {
            b.chosen.lock().unwrap().on_withdrawn = Some(f);
        }
    }

    /// Whether a task the assistant chose the background for has not ended.
    pub fn has_chosen(&self) -> bool {
        let b = self.background.as_ref();
        b.is_some_and(|b| !b.chosen.lock().unwrap().open.is_empty())
    }

    /// Whether a chosen task runs on that he was not told of here yet: true
    /// once per task (a Stop says so, the next one only stops).
    pub fn tell_of_chosen(&self) -> bool {
        let Some(b) = &self.background else {
            return false;
        };
        let mut new = false;
        // All of them: one line tells of every task that runs.
        for open in &mut b.chosen.lock().unwrap().open {
            new |= !std::mem::replace(&mut open.told, true);
        }
        new
    }

    /// The chosen task his next words may be about. `asking`: a background step
    /// waits for his answer. Then it is the running task, unless the assistant
    /// he talks to is at work or asked him something since; else the newest
    /// one, for [`HEARD_FOR`] and only while he asked for nothing new.
    fn chosen_heard(&self, asking: bool) -> Option<(WorkerId, String)> {
        let b = self.background.as_ref()?;
        let chosen = b.chosen.lock().unwrap();
        let open = if asking {
            let current = b.current.load(Ordering::SeqCst);
            chosen.open.iter().find(|o| o.id == current)?
        } else {
            chosen.open.last()?
        };
        let newest = open.requests == self.talk.requests();
        let about_it = if asking {
            newest || !self.primary_cancel.is_running() && !self.talk.asks.load(Ordering::SeqCst)
        } else {
            newest && open.began.elapsed() < HEARD_FOR
        };
        about_it.then(|| (open.id, open.task.text.clone()))
    }

    /// "No, do it here" / "on my screen" about the task the assistant chose the
    /// background for (`asking` as a background step waits for his answer):
    /// that task alone is cancelled (also when it still waits its turn) and its
    /// request, with `said` after it, runs as a new primary turn, never routed
    /// again. False, and nothing done, for any other words or without such a
    /// task.
    pub fn bring_here(&self, said: &str, asking: bool) -> bool {
        self.taken_with(asking, |task| super::asked::brings_here(said, task))
            .map(|task| self.queue_moved(task, said))
            .is_some()
    }

    /// "Never mind" / "no, cancel that" about such a task: it alone is
    /// cancelled. False as for [`bring_here`](Self::bring_here).
    pub fn call_off(&self, said: &str, asking: bool) -> bool {
        self.taken_with(asking, |task| super::asked::calls_off(said, task))
            .is_some()
    }

    /// The Stop key, or a spoken stop: cancel the chosen task his words would
    /// be about now. False without one.
    pub fn stop_chosen(&self, asking: bool) -> bool {
        self.taken_with(asking, |_| true).is_some()
    }

    fn taken_with(&self, asking: bool, wants: impl Fn(&str) -> bool) -> Option<Carried> {
        let (id, _) = self.chosen_heard(asking).filter(|(_, task)| wants(task))?;
        self.background.as_ref()?.take(id)
    }

    /// Whether `id`, which has ended, was taken back while it ran (said once):
    /// what it opened and still downloads is to be closed.
    pub fn was_withdrawn(&self, id: WorkerId) -> bool {
        self.background.as_ref().is_some_and(|b| {
            let mut chosen = b.chosen.lock().unwrap();
            let before = chosen.withdrawn.len();
            chosen.withdrawn.retain(|w| *w != id);
            chosen.withdrawn.len() < before
        })
    }

    /// The chosen task `id` could not run on the back desk: do it on his screen
    /// instead. False when it is none.
    pub fn redo_here(&self, id: WorkerId) -> bool {
        let Some(b) = &self.background else {
            return false;
        };
        let task = {
            let mut chosen = b.chosen.lock().unwrap();
            // Its error is told a moment before it has ended.
            let failed = chosen.failed.take_if(|(w, _)| *w == id).map(|(_, t)| t);
            failed.or_else(|| chosen.remove(id))
        };
        task.map(|task| self.queue_moved(task, "")).is_some()
    }
}
