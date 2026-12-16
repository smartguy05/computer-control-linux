//! Runs the primary assistant's queue and spawns extra assistants.

use super::{MAX_WORKERS, Route, route};
use crate::event::{AgentEvent, WorkerId};
use crate::session::{Agent, CancelFlag};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{self, UnboundedSender};

/// Builds a fresh [`Agent`] for each assistant.
pub type AgentFactory = Arc<dyn Fn() -> Agent + Send + Sync>;

struct Queued {
    generation: u64,
    request: String,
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
}

impl Coordinator {
    /// Start the primary assistant (worker `0`).
    pub fn new(factory: AgentFactory, events: UnboundedSender<AgentEvent>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<Queued>();
        let primary_cancel = CancelFlag::new();
        let generation = Arc::new(AtomicU64::new(0));
        let mut agent = factory();
        let (cancel, gen_now, ev) = (primary_cancel.clone(), generation.clone(), events.clone());
        tokio::spawn(async move {
            while let Some(item) = rx.recv().await {
                if item.generation != gen_now.load(Ordering::SeqCst) {
                    continue;
                }
                cancel.reset();
                let _ = agent.run_turn(0, &item.request, &ev, &cancel).await;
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
        }
    }

    /// Number of extra assistants currently running.
    pub fn active_extras(&self) -> usize {
        self.extras.lock().unwrap().len()
    }

    /// Submit a request; returns the worker that will handle it.
    pub fn submit(&self, request: &str) -> WorkerId {
        match route(request) {
            Route::Parallel(body) if !body.is_empty() && self.active_extras() + 1 < MAX_WORKERS => {
                self.spawn_extra(body)
            }
            Route::Parallel(body) | Route::Primary(body) => {
                let generation = self.generation.load(Ordering::SeqCst);
                let _ = self.primary.send(Queued {
                    generation,
                    request: body,
                });
                0
            }
        }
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

    /// Stop one worker.
    pub fn cancel(&self, worker: WorkerId) {
        if worker == 0 {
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

    /// Stop everything and drop queued requests.
    pub fn cancel_all(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.primary_cancel.cancel();
        for (_, flag) in self.extras.lock().unwrap().iter() {
            flag.cancel();
        }
    }
}
