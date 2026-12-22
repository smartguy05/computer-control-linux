//! Runs the primary assistant's queue, the background queue (one task at a time
//! on the back desk) and, without a back desk, extra assistants.

use super::{BACKGROUND_BASE, MAX_WORKERS, Route, SCHEDULED_BASE, route};
use crate::event::{AgentEvent, WorkerId};
use crate::session::{Agent, CancelFlag, Supersede};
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
    /// Run on the stronger model (a retry the user said yes to).
    strong: bool,
}

/// Owns the assistants. Must be created inside a Tokio runtime.
pub struct Coordinator {
    factory: AgentFactory,
    events: UnboundedSender<AgentEvent>,
    primary: UnboundedSender<Queued>,
    primary_cancel: CancelFlag,
    /// Bumped by [`Coordinator::cancel_all`] so queued requests are dropped.
    generation: Arc<AtomicU64>,
    extras: Arc<Mutex<Vec<(WorkerId, CancelFlag)>>>,
    next_id: AtomicUsize,
    background: Option<Background>,
    intercept: Mutex<Option<Interceptor>>,
    /// The model for a retry the user asked for ([`Coordinator::submit_strong`]).
    strong: Arc<Mutex<Option<Arc<dyn ChatModel>>>>,
}

/// The back desk's queue. Tasks run one at a time, each on a fresh agent.
struct Background {
    queue: UnboundedSender<(WorkerId, String, u64)>,
    cancel: CancelFlag,
    /// The task running now (0 = none).
    current: Arc<AtomicUsize>,
    /// Tasks submitted and not finished yet (running or queued).
    pending: Arc<AtomicUsize>,
    next_id: AtomicUsize,
    next_scheduled: AtomicUsize,
    /// Bumped by [`Coordinator::cancel_background`] so queued tasks are dropped.
    generation: Arc<AtomicU64>,
}

impl Background {
    fn start(factory: AgentFactory, events: UnboundedSender<AgentEvent>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(WorkerId, String, u64)>();
        let cancel = CancelFlag::new();
        let current = Arc::new(AtomicUsize::new(0));
        let pending = Arc::new(AtomicUsize::new(0));
        let generation = Arc::new(AtomicU64::new(0));
        let (c, cur, pend, gen_now) = (
            cancel.clone(),
            current.clone(),
            pending.clone(),
            generation.clone(),
        );
        tokio::spawn(async move {
            while let Some((id, request, generation)) = rx.recv().await {
                if generation == gen_now.load(Ordering::SeqCst) {
                    c.reset();
                    cur.store(id, Ordering::SeqCst);
                    let mut agent = factory();
                    let _ = agent.run_turn(id, &request, &events, &c).await;
                    cur.store(0, Ordering::SeqCst);
                }
                pend.fetch_sub(1, Ordering::SeqCst);
            }
        });
        Self {
            queue: tx,
            cancel,
            current,
            pending,
            next_id: AtomicUsize::new(BACKGROUND_BASE),
            next_scheduled: AtomicUsize::new(SCHEDULED_BASE),
            generation,
        }
    }

    fn submit(&self, request: String, scheduled: bool) -> WorkerId {
        let ids = if scheduled {
            &self.next_scheduled
        } else {
            &self.next_id
        };
        let id = ids.fetch_add(1, Ordering::SeqCst);
        self.pending.fetch_add(1, Ordering::SeqCst);
        let generation = self.generation.load(Ordering::SeqCst);
        let _ = self.queue.send((id, request, generation));
        id
    }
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
        let background = background.map(|f| Background::start(f, events.clone()));
        let (tx, mut rx) = mpsc::unbounded_channel::<Queued>();
        let primary_cancel = CancelFlag::new();
        let generation = Arc::new(AtomicU64::new(0));
        let mut agent = factory();
        let (cancel, gen_now, ev) = (primary_cancel.clone(), generation.clone(), events.clone());
        let strong: Arc<Mutex<Option<Arc<dyn ChatModel>>>> = Arc::default();
        let (strong_model, requeue) = (strong.clone(), tx.clone());
        tokio::spawn(async move {
            while let Some(item) = rx.recv().await {
                if item.generation != gen_now.load(Ordering::SeqCst) {
                    continue;
                }
                cancel.reset();
                // Stopped between the check and the reset (`cancel_all`,
                // `restart_foreground` bump the generation first): dropped.
                if item.generation != gen_now.load(Ordering::SeqCst) {
                    continue;
                }
                // A retry on the stronger model keeps this assistant's history.
                let swap = item
                    .strong
                    .then(|| strong_model.lock().unwrap().clone())
                    .flatten();
                let normal = swap.map(|m| std::mem::replace(&mut agent.model, m));
                cancel.start_running();
                let _ = agent.run_turn(0, &item.request, &ev, &cancel).await;
                let unread = cancel.finish_running();
                if let Some(m) = normal {
                    agent.model = m;
                }
                // Said as the turn ended: it becomes the next request.
                if !unread.is_empty() && item.generation == gen_now.load(Ordering::SeqCst) {
                    let _ = requeue.send(Queued {
                        generation: item.generation,
                        request: unread.join(" "),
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
            extras: Arc::new(Mutex::new(Vec::new())),
            next_id: AtomicUsize::new(1),
            background,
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
    /// notes (a spoken stop); extra assistants and background tasks go on.
    pub fn stop_foreground(&self) {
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
        match route(request) {
            Route::Background(body) if !body.is_empty() && self.background.is_some() => {
                let b = self.background.as_ref().expect("checked");
                (b.submit(body, false), false)
            }
            Route::Background(body)
                if !body.is_empty() && self.active_extras() + 1 < MAX_WORKERS =>
            {
                (self.spawn_extra(body), false)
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
        let generation = self.generation.load(Ordering::SeqCst);
        let _ = self.primary.send(Queued {
            generation,
            request,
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

    /// Queue a scheduled task on the back desk. `None` without one.
    pub fn submit_scheduled(&self, request: &str) -> Option<WorkerId> {
        let b = self.background.as_ref()?;
        Some(b.submit(request.trim().to_string(), true))
    }

    fn spawn_extra(&self, request: String) -> WorkerId {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let cancel = CancelFlag::new();
        self.extras.lock().unwrap().push((id, cancel.clone()));
        let mut agent = (self.factory)();
        let (events, extras) = (self.events.clone(), self.extras.clone());
        tokio::spawn(async move {
            let _ = agent.run_turn(id, &request, &events, &cancel).await;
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
            b.generation.fetch_add(1, Ordering::SeqCst);
            b.cancel.cancel();
        }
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
        for (_, flag) in self.extras.lock().unwrap().iter() {
            flag.cancel();
        }
    }
}
