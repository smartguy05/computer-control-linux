//! The tasks the assistant chose the background for by itself
//! (`background.by_context`): his own request, on the back desk or not at all,
//! back to his screen when he says so ("no, do it here"), and gone when he
//! wants none of it ("never mind").
//!
//! His words are about such a task only while its "I'll … and tell you when
//! it's ready." is the last thing between him and the assistant, or while a
//! step of it asks him ([`Coordinator::chosen_heard`]). "Here" said to anything
//! else is an answer to that, and a task runs on.

use super::queue::{Background, By};
use super::{BackgroundTask, Coordinator, Handed, is_background, is_handed, is_scheduled};
use crate::action::risk::Consent;
use crate::event::WorkerId;
use crate::session::Carried;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, MutexGuard};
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

    pub(super) fn asks(&self) -> bool {
        self.asks.load(Ordering::SeqCst)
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
    /// He was told how it ended ([`Coordinator::told_end`]).
    over: bool,
    /// He pressed Stop since: it never comes to his screen by itself.
    stays: bool,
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
    /// Every task that has not ended, in the order they run.
    listed: Vec<BackgroundTask>,
    /// Ended without a result, and he was not told so yet.
    failed: Vec<Open>,
    /// Taken back, however far they were: nothing more is said of them.
    called_off: Vec<WorkerId>,
    /// Every task with an id below these ([`Background::stop_all`]) too.
    called_off_below: [WorkerId; 3],
}

impl Chosen {
    fn add(&mut self, id: WorkerId, task: Carried, requests: u64) {
        self.open.push(Open {
            id,
            task,
            began: Instant::now(),
            requests,
            told: false,
            over: false,
            stays: false,
        });
    }

    fn remove(&mut self, id: WorkerId) -> Option<Open> {
        let at = self.open.iter().position(|o| o.id == id)?;
        Some(self.open.remove(at))
    }

    fn remove_failed(&mut self, id: WorkerId) -> Option<Open> {
        let at = self.failed.iter().position(|o| o.id == id)?;
        Some(self.failed.remove(at))
    }

    /// The newest one he was not told the end of.
    fn newest(&self) -> Option<&Open> {
        let open = self.open.iter().chain(&self.failed);
        open.filter(|o| !o.over).max_by_key(|o| o.id)
    }

    pub(super) fn is_called_off(&self, id: WorkerId) -> bool {
        let kind = match id {
            _ if is_scheduled(id) => 2,
            _ if is_handed(id) => 1,
            _ => 0,
        };
        self.called_off.contains(&id) || is_background(id) && id < self.called_off_below[kind]
    }

    /// The queue takes `id` on, for `request`.
    pub(super) fn list(&mut self, worker: WorkerId, request: &str) {
        self.listed.push(BackgroundTask {
            worker,
            request: request.to_string(),
            waits: true,
        });
    }

    fn unlist(&mut self, id: WorkerId) -> bool {
        let before = self.listed.len();
        self.listed.retain(|t| t.worker != id);
        self.listed.len() < before
    }

    /// `id` has ended, with a result or not; whether it was a chosen one.
    pub(super) fn end(&mut self, id: WorkerId, ok: bool) -> bool {
        self.unlist(id);
        let ended = self.remove(id);
        let chosen = ended.is_some();
        if !ok {
            self.failed.extend(ended.filter(|o| !o.over));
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
        self.enqueue(request, By::Handed, Some(consent), |chosen, id| {
            // Before it is sent: it may end at once.
            chosen.add(id, task, requests);
        })
    }

    /// Take `id` off the back desk: stopped when it runs, dropped when it waits.
    fn take(&self, id: WorkerId) -> Option<Carried> {
        let mut chosen = self.chosen.lock().unwrap();
        if let Some(failed) = chosen.remove_failed(id) {
            chosen.called_off.push(id);
            return Some(failed.task);
        }
        let task = chosen.remove(id)?.task;
        self.end_now(chosen, id);
        Some(task)
    }

    /// The tasks that have not ended, in the order they run.
    pub(super) fn list(&self) -> Vec<BackgroundTask> {
        let chosen = self.chosen.lock().unwrap();
        let current = self.current.load(Ordering::SeqCst);
        let waits = |t: &BackgroundTask| BackgroundTask {
            waits: t.worker != current,
            ..t.clone()
        };
        chosen.listed.iter().map(waits).collect()
    }

    /// End `id`, whoever asked for it; false when it is not there any more.
    pub(super) fn stop_one(&self, id: WorkerId) -> bool {
        let mut chosen = self.chosen.lock().unwrap();
        if !chosen.listed.iter().any(|t| t.worker == id) {
            return false;
        }
        chosen.remove(id);
        self.end_now(chosen, id);
        true
    }

    /// Stop `id` when it runs, drop it when it waits, and say nothing more of it.
    fn end_now(&self, mut chosen: MutexGuard<'_, Chosen>, id: WorkerId) {
        chosen.unlist(id);
        chosen.called_off.push(id);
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
    }

    /// Every task there is now is stopped: the queue drops it, none can be
    /// brought to his screen any more, and nothing more is said of it. With
    /// the list held, as a new task is numbered: one is stopped and silent, or
    /// neither.
    pub(super) fn stop_all(&self) {
        let mut chosen = self.chosen.lock().unwrap();
        self.generation.fetch_add(1, Ordering::SeqCst);
        chosen.called_off_below = self.next_ids();
        chosen.open.clear();
        chosen.failed.clear();
        chosen.listed.clear();
        self.cancel.cancel();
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

    /// Whether `id` is a task the assistant chose the background for, which runs
    /// on his own words ([`Asked::task`](super::Asked::task)), and has not ended.
    pub fn is_chosen(&self, id: WorkerId) -> bool {
        let b = self.background.as_ref();
        b.is_some_and(|b| b.chosen.lock().unwrap().open.iter().any(|o| o.id == id))
    }

    /// Whether a task the assistant chose the background for has not ended.
    pub fn has_chosen(&self) -> bool {
        let b = self.background.as_ref();
        b.is_some_and(|b| b.chosen.lock().unwrap().open.iter().any(|o| !o.over))
    }

    /// Whether a chosen task runs on that he was not told of here yet: true
    /// once per task (a Stop says so, the next one only stops).
    pub fn tell_of_chosen(&self) -> bool {
        let Some(b) = &self.background else {
            return false;
        };
        let mut new = false;
        // All of them: one line tells of every task that runs.
        let mut chosen = b.chosen.lock().unwrap();
        for open in chosen.open.iter_mut().filter(|o| !o.over) {
            new |= !std::mem::replace(&mut open.told, true);
        }
        new
    }

    /// The chosen task his next words may be about. `asking`: a background step
    /// waits for his answer. Then it is the running task, unless the assistant
    /// he talks to is at work or asked him something since; else the newest
    /// one, for [`HEARD_FOR`] and only while he asked for nothing new.
    pub(super) fn chosen_heard(&self, asking: bool) -> Option<(WorkerId, String)> {
        let b = self.background.as_ref()?;
        let chosen = b.chosen.lock().unwrap();
        let open = if asking {
            let current = b.current.load(Ordering::SeqCst);
            chosen.open.iter().find(|o| o.id == current)?
        } else {
            chosen.newest()?
        };
        let newest = open.requests == self.talk.requests();
        let about_it = if asking {
            // At work also with a request that has not begun yet.
            let at_work =
                self.primary_cancel.is_running() || self.waiting.load(Ordering::SeqCst) > 0;
            newest || !at_work && !self.talk.asks()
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
            let left = |o: &Open| o.id == id && o.stays;
            if chosen.open.iter().chain(&chosen.failed).any(left) {
                return false;
            }
            // Its error is told a moment before it has ended.
            chosen.remove_failed(id).or_else(|| chosen.remove(id))
        };
        task.map(|open| self.queue_moved(open.task, "")).is_some()
    }

    /// He pressed Stop: a chosen task that goes on, or whose failure he does not
    /// know of yet, is not done on his screen when it cannot run
    /// ([`redo_here`](Self::redo_here)).
    pub fn keep_off_screen(&self) {
        if let Some(b) = &self.background {
            let mut chosen = b.chosen.lock().unwrap();
            let Chosen { open, failed, .. } = &mut *chosen;
            open.iter_mut().chain(failed).for_each(|o| o.stays = true);
        }
    }

    /// He is being told how `id` ended, a moment before or after it has: it
    /// does not run on any more, and is not to be taken back.
    pub fn told_end(&self, id: WorkerId) {
        if let Some(b) = &self.background {
            let mut chosen = b.chosen.lock().unwrap();
            chosen.remove_failed(id);
            if let Some(open) = chosen.open.iter_mut().find(|o| o.id == id) {
                open.over = true;
            }
        }
    }

    /// Whether he took the background task `id` back or stopped it: then
    /// nothing more is said of it, not even what was on its way.
    pub fn was_called_off(&self, id: WorkerId) -> bool {
        let b = self.background.as_ref();
        b.is_some_and(|b| b.chosen.lock().unwrap().is_called_off(id))
    }

    /// The running task ends by his answer to its question: as called off.
    pub fn call_off_running(&self) {
        if let Some(b) = &self.background {
            let current = b.current.load(Ordering::SeqCst);
            if current != 0 {
                b.chosen.lock().unwrap().called_off.push(current);
            }
        }
    }
}
