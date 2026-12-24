//! Runs the primary assistant's queue, the background queue (one task at a time
//! on the back desk) and, without a back desk, extra assistants.

use super::chosen::Talk;
use super::queue::{Asides, Background, By};
use super::telling::Told;
use super::{HANDED_EXTRA_BASE, Handed, MAX_WORKERS, Route, route};
use crate::action::risk::Consent;
use crate::event::{AgentEvent, WorkerId};
use crate::session::{Agent, CancelFlag, Carried, Supersede};
use crate::traits::ChatModel;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{self, UnboundedSender};

/// Builds a fresh [`Agent`] for each assistant.
pub type AgentFactory = Arc<dyn Fn() -> Agent + Send + Sync>;

/// Sees every request first; returns true when it handled it ("show me" after a
/// background hand-off, "stop the background task").
pub type Interceptor = Arc<dyn Fn(&str) -> bool + Send + Sync>;

struct Queued {
    generation: u64,
    request: String,
    /// A task he brought here with `request` ([`Coordinator::bring_here`]).
    moved: Option<Carried>,
    /// Run on the stronger model (a retry the user said yes to).
    strong: bool,
}

/// Owns the assistants. Must be created inside a Tokio runtime.
pub struct Coordinator {
    factory: AgentFactory,
    events: UnboundedSender<AgentEvent>,
    primary: UnboundedSender<Queued>,
    pub(super) primary_cancel: CancelFlag,
    /// Bumped by [`Coordinator::cancel_all`] so queued requests are dropped.
    generation: Arc<AtomicU64>,
    /// Requests queued on the primary assistant that it has not begun.
    pub(super) waiting: Arc<AtomicUsize>,
    extras: Arc<Mutex<Vec<(WorkerId, CancelFlag)>>>,
    next_id: AtomicUsize,
    next_handed: AtomicUsize,
    pub(super) background: Option<Background>,
    /// What passed between him and the primary assistant.
    pub(super) talk: Talk,
    /// Questions background tasks ended with, for the primary assistant.
    asides: Asides,
    intercept: Mutex<Option<Interceptor>>,
    /// The model for a retry the user asked for ([`Coordinator::submit_strong`]).
    strong: Arc<Mutex<Option<Arc<dyn ChatModel>>>>,
}

impl Coordinator {
    /// Start the primary assistant (worker `0`). Background requests run on extra
    /// assistants that share the desktop.
    pub fn new(factory: AgentFactory, events: UnboundedSender<AgentEvent>) -> Self {
        Self::with_background(factory, None, events)
    }

    /// Like [`new`](Self::new), with background requests queued on agents from
    /// `background` (the back desk), one at a time.
    pub fn with_background(
        factory: AgentFactory,
        background: Option<AgentFactory>,
        events: UnboundedSender<AgentEvent>,
    ) -> Self {
        let asides = Asides::default();
        let background = background.map(|f| Background::start(f, events.clone(), asides.clone()));
        let (tx, mut rx) = mpsc::unbounded_channel::<Queued>();
        let primary_cancel = CancelFlag::new();
        let extras: Arc<Mutex<Vec<(WorkerId, CancelFlag)>>> = Arc::default();
        let beside = extras.clone();
        let generation = Arc::new(AtomicU64::new(0));
        let waiting = Arc::new(AtomicUsize::new(0));
        let left = waiting.clone();
        let mut agent = factory();
        let (cancel, gen_now, ev) = (primary_cancel.clone(), generation.clone(), events.clone());
        let strong: Arc<Mutex<Option<Arc<dyn ChatModel>>>> = Arc::default();
        let (strong_model, requeue, told) = (strong.clone(), tx.clone(), asides.clone());
        let talk = Talk::default();
        let talked = talk.clone();
        tokio::spawn(async move {
            while let Some(item) = rx.recv().await {
                if item.generation != gen_now.load(Ordering::SeqCst) {
                    left.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                cancel.reset();
                // Stopped between the check and the reset (`cancel_all`,
                // `restart_foreground` bump the generation first): dropped.
                if item.generation != gen_now.load(Ordering::SeqCst) {
                    left.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                // After the reset: one that starts from here on says so itself
                // (`spawn_extra`).
                if !beside.lock().unwrap().is_empty() {
                    cancel.share_desktop();
                }
                // A retry on the stronger model keeps this assistant's history.
                let swap = item
                    .strong
                    .then(|| strong_model.lock().unwrap().clone())
                    .flatten();
                let normal = swap.map(|m| std::mem::replace(&mut agent.model, m));
                super::queue::tell(&told, &mut agent.history);
                cancel.start_running();
                left.fetch_sub(1, Ordering::SeqCst);
                let _ = match item.moved {
                    Some(task) => agent.run_moved(0, task, item.request, &ev, &cancel).await,
                    None => agent.run_turn(0, &item.request, &ev, &cancel).await,
                };
                talked.answered(agent.history.ends_with_question());
                let unread = cancel.finish_running();
                if let Some(m) = normal {
                    agent.model = m;
                }
                // Said as the turn ended: it becomes the next request.
                if !unread.is_empty() && item.generation == gen_now.load(Ordering::SeqCst) {
                    talked.requested();
                    left.fetch_add(1, Ordering::SeqCst);
                    let _ = requeue.send(Queued {
                        generation: item.generation,
                        request: unread.join(" "),
                        moved: None,
                        strong: false,
                    });
                }
            }
        });
        Self {
            factory,
            events,
            primary: tx,
            primary_cancel,
            generation,
            waiting,
            extras,
            next_id: AtomicUsize::new(1),
            next_handed: AtomicUsize::new(HANDED_EXTRA_BASE),
            background,
            talk,
            asides,
            intercept: Mutex::new(None),
            strong,
        }
    }

    /// Let `f` handle requests before any assistant sees them.
    pub fn set_interceptor(&self, f: Interceptor) {
        *self.intercept.lock().unwrap() = Some(f);
    }

    /// Number of extra assistants currently running.
    pub fn active_extras(&self) -> usize {
        self.extras.lock().unwrap().len()
    }

    /// Whether an assistant is working on the user's own desktop now (the
    /// primary turn or an extra assistant; not the back desk's).
    pub fn foreground_running(&self) -> bool {
        self.primary_cancel.is_running() || self.active_extras() > 0
    }

    /// Whether anything of the foreground runs or waits its turn (what
    /// [`cancel_all`](Self::cancel_all) would end).
    pub fn foreground_pending(&self) -> bool {
        self.foreground_running() || self.waiting.load(Ordering::SeqCst) > 0
    }

    /// Whether `said` is him stopping the running foreground turn, as the
    /// routing of a request would take it (a stop word in what steers it).
    pub fn stops_foreground(&self, said: &str) -> bool {
        self.primary_cancel.is_running()
            && !self.names_background_stop(said)
            && matches!(route(said), Route::Primary(body)
                if crate::session::interpret(&body, crate::action::risk::Risk::Normal)
                    == crate::session::Answer::Stop)
    }

    /// Submit a request; returns the worker that will handle it (`0` too when the
    /// interceptor handled it).
    pub fn submit(&self, request: &str) -> WorkerId {
        self.try_submit(request).unwrap_or(0)
    }

    /// Like [`submit`](Self::submit), but says when nothing was queued because the
    /// interceptor handled the request.
    pub fn try_submit(&self, request: &str) -> Option<WorkerId> {
        self.submit_routed(request).map(|(worker, _)| worker)
    }

    /// Like [`submit`](Self::submit), but says whether a new turn was queued on
    /// the primary assistant: not when the interceptor handled it, it went to
    /// the back desk or an extra assistant, or it steered or stopped the turn
    /// running (the voice's timing stamps belong only to such a turn).
    pub fn submit_foreground(&self, request: &str) -> bool {
        self.submit_routed(request)
            .is_some_and(|(_, queued)| queued)
    }

    /// The voice's carry-on: he went on talking after `request`'s first part
    /// was sent. When the foreground turn has planned nothing that acts or
    /// answers ([`CancelFlag::supersede`], checked and stopped under one
    /// lock, so no step starts in between), it stops quietly (no error, no
    /// history: it was not him stopping it), queued requests and the notes it
    /// did not read are dropped, as [`cancel_all`](Self::cancel_all) does for
    /// the primary assistant, and `request`, the joined words, is queued as a
    /// new primary turn: never a steering note for the turn being stopped,
    /// never routed or intercepted again (its first part already was).
    /// Otherwise nothing changes and the answer says why. Background tasks
    /// and extra assistants are left alone.
    pub fn restart_foreground(&self, request: &str) -> Supersede {
        let outcome = self.primary_cancel.supersede();
        if outcome == Supersede::Replaced {
            self.generation.fetch_add(1, Ordering::SeqCst);
            self.primary_cancel.take_notes();
            self.queue_primary(request.trim().to_string(), false);
        }
        outcome
    }

    /// Pass `note` to the running foreground turn (read at its next step),
    /// without routing it; false, and nothing kept, when none runs.
    pub fn note_foreground(&self, note: &str) -> bool {
        self.primary_cancel.note_if_running(note.trim())
    }

    /// Stop the foreground turn and drop its queued requests and unread
    /// notes (a spoken stop); extra assistants and background tasks go on, but
    /// for one the assistant just chose the background for by itself.
    pub fn stop_foreground(&self) {
        self.stop_chosen(false);
        self.keep_off_screen();
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.primary_cancel.cancel();
        self.primary_cancel.take_notes();
    }

    fn submit_routed(&self, request: &str) -> Option<(WorkerId, bool)> {
        let intercept = self.intercept.lock().unwrap().clone();
        if intercept.is_some_and(|f| f(request.trim())) {
            return None;
        }
        Some(self.route(request))
    }

    /// The worker, and whether a new primary turn was queued.
    fn route(&self, request: &str) -> (WorkerId, bool) {
        // "Cancel the flight search in the background", with several there: for the
        // assistant and its tool, neither a new task nor a stop of its turn.
        if self.names_background_stop(request) {
            let request = request.trim().to_string();
            let noted = self.primary_cancel.note_if_running(request.clone());
            if !noted {
                self.queue_primary(request, false);
            }
            return (0, !noted);
        }
        match route(request) {
            Route::Background(body) if !body.is_empty() && self.background.is_some() => {
                let b = self.background.as_ref().expect("checked");
                (b.submit(body, By::User, None), false)
            }
            Route::Background(body)
                if !body.is_empty() && self.active_extras() + 1 < MAX_WORKERS =>
            {
                (self.spawn_extra(body, None, &self.next_id), false)
            }
            Route::Primary(body) if self.primary_cancel.is_running() => {
                // While the assistant works, what the user says steers it ("no, the
                // other site"); a stop word stops it.
                if crate::session::interpret(&body, crate::action::risk::Risk::Normal)
                    == crate::session::Answer::Stop
                {
                    self.primary_cancel.cancel();
                    (0, false)
                } else if !self.primary_cancel.note_if_running(body.clone()) {
                    self.queue_primary(body, false);
                    (0, true)
                } else {
                    (0, false)
                }
            }
            Route::Background(body) | Route::Primary(body) => {
                self.queue_primary(body, false);
                (0, true)
            }
        }
    }

    fn queue_primary(&self, request: String, strong: bool) {
        self.queue(request, strong, None);
    }

    /// Queue `task` on the primary assistant, brought there with `said`.
    pub(super) fn queue_moved(&self, task: Carried, said: &str) {
        self.queue(said.trim().to_string(), false, Some(task));
    }

    fn queue(&self, request: String, strong: bool, moved: Option<Carried>) {
        self.talk.requested();
        let generation = self.generation.load(Ordering::SeqCst);
        self.waiting.fetch_add(1, Ordering::SeqCst);
        let _ = self.primary.send(Queued {
            generation,
            request,
            moved,
            strong,
        });
    }

    /// The model a retry runs on ([`submit_strong`](Self::submit_strong)).
    pub fn set_strong_model(&self, model: Arc<dyn ChatModel>) {
        *self.strong.lock().unwrap() = Some(model);
    }

    /// Whether a stronger model is set for retries.
    pub fn has_strong_model(&self) -> bool {
        self.strong.lock().unwrap().is_some()
    }

    /// Queue `request` once on the primary assistant with the stronger model (on
    /// the usual one when none is set). Skips the interceptor and the routing.
    pub fn submit_strong(&self, request: &str) {
        self.queue_primary(request.to_string(), true);
    }

    /// Queue a scheduled task on the back desk, with what his words allowed
    /// when he scheduled it. `None` without one.
    pub fn submit_scheduled(&self, request: &str, consent: Consent) -> Option<WorkerId> {
        let b = self.background.as_ref()?;
        Some(b.submit(request.trim().to_string(), By::Schedule, Some(consent)))
    }

    /// Start `request`, worded by the assistant he talks to, in the background
    /// now: where "in the background, …" goes ([`route`]), with the same rules
    /// (its agent's, its approvals). `None` when there is no room for another
    /// assistant beside him. `consent`: what his words allowed the turn that
    /// starts it.
    pub fn start_background(&self, request: &str, consent: Consent) -> Option<Handed> {
        let request = request.trim().to_string();
        if let Some(b) = &self.background {
            let waits = self.background_pending() > 0;
            let worker = b.submit(request, By::Handed, Some(consent));
            return Some(Handed { worker, waits });
        }
        (self.active_extras() + 1 < MAX_WORKERS).then(|| Handed {
            worker: self.spawn_extra(request, Some(consent), &self.next_handed),
            waits: false,
        })
    }

    /// An assistant beside the primary one, on the same desktop: neither can
    /// tell from its own steps what waits on a line (`share_desktop`).
    /// `consent`: what he allowed it, when `request` is not in his own words.
    fn spawn_extra(
        &self,
        request: String,
        consent: Option<Consent>,
        ids: &AtomicUsize,
    ) -> WorkerId {
        let id = ids.fetch_add(1, Ordering::SeqCst);
        let cancel = CancelFlag::new();
        cancel.share_desktop();
        self.extras.lock().unwrap().push((id, cancel.clone()));
        self.primary_cancel.share_desktop();
        let mut agent = (self.factory)();
        let (events, extras) = (self.events.clone(), self.extras.clone());
        let told = Told::of(id);
        tokio::spawn(async move {
            told.wait().await;
            let _ = match consent {
                Some(c) => agent.run_task(id, &request, c, &events, &cancel).await,
                None => agent.run_turn(id, &request, &events, &cancel).await,
            };
            extras.lock().unwrap().retain(|(w, _)| *w != id);
        });
        id
    }

    /// Background tasks running or queued.
    pub fn background_pending(&self) -> usize {
        self.background
            .as_ref()
            .map_or(0, |b| b.pending.load(Ordering::SeqCst))
    }

    /// Stop the running background task and drop queued ones.
    pub fn cancel_background(&self) {
        if let Some(b) = &self.background {
            b.stop_all();
        }
        // After the generation, so a task ending just now leaves none either.
        self.asides.lock().unwrap().clear();
    }

    /// Hold (or release) the running background task between steps, while the
    /// user takes over the back desk.
    pub fn pause_background(&self, paused: bool) {
        if let Some(b) = &self.background {
            if paused {
                b.cancel.pause();
            } else {
                b.cancel.resume();
            }
        }
    }

    /// Stop one worker.
    pub fn cancel(&self, worker: WorkerId) {
        if super::is_background(worker) {
            if let Some(b) = &self.background
                && b.current.load(Ordering::SeqCst) == worker
            {
                b.cancel.cancel();
            }
        } else if worker == 0 {
            self.primary_cancel.cancel();
        } else if let Some((_, flag)) = self
            .extras
            .lock()
            .unwrap()
            .iter()
            .find(|(w, _)| *w == worker)
        {
            flag.cancel();
        }
    }

    /// Stop foreground work and drop queued requests. Background tasks keep going:
    /// they never touch the user's screen ([`cancel_background`](Self::cancel_background)).
    pub fn cancel_all(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.primary_cancel.cancel();
        self.primary_cancel.take_notes();
        self.keep_off_screen();
        self.asides.lock().unwrap().clear();
        for (_, flag) in self.extras.lock().unwrap().iter() {
            flag.cancel();
        }
    }
}
