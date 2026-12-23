//! The back desk's queue: background tasks, one at a time, each on a fresh
//! agent, numbered by who worded them.

use super::{AgentFactory, BACKGROUND_BASE, HANDED_BASE, SCHEDULED_BASE, is_scheduled};
use crate::event::{AgentEvent, WorkerId};
use crate::session::CancelFlag;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{self, UnboundedSender};

/// Who worded a background task, which decides its id.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum By {
    /// "In the background, …": his own words.
    User,
    /// The assistant he talks to, with its `background` tool.
    Handed,
    Schedule,
}

/// Exchanges the assistant he talks to must know of: a background task that
/// ended by asking him something, so his answer means something to it.
pub(super) type Asides = Arc<Mutex<Vec<(String, String)>>>;

/// Longest question kept for that, in words.
const ASIDE_WORDS: usize = 40;

/// The exchange to keep when a background task for `request` ended with
/// `answer`: only when it asks him something, and only that sentence.
fn aside(request: &str, answer: &str) -> Option<(String, String)> {
    let question = crate::spoken::question(answer)?;
    let cut: Vec<&str> = question.split_whitespace().collect();
    let start = cut.len().saturating_sub(ASIDE_WORDS);
    let question = cut[start..].join(" ");
    Some((format!("In the background: {request}"), question))
}

/// The back desk's queue. Tasks run one at a time, each on a fresh agent.
pub(super) struct Background {
    queue: UnboundedSender<(WorkerId, String, u64)>,
    pub(super) cancel: CancelFlag,
    /// The task running now (0 = none).
    pub(super) current: Arc<AtomicUsize>,
    /// Tasks submitted and not finished yet (running or queued).
    pub(super) pending: Arc<AtomicUsize>,
    next_id: AtomicUsize,
    next_handed: AtomicUsize,
    next_scheduled: AtomicUsize,
    /// Bumped by [`Coordinator::cancel_background`] so queued tasks are dropped.
    pub(super) generation: Arc<AtomicU64>,
}

impl Background {
    pub(super) fn start(
        factory: AgentFactory,
        events: UnboundedSender<AgentEvent>,
        asides: Asides,
    ) -> Self {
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
                    let ended = agent.run_turn(id, &request, &events, &c).await;
                    if !is_scheduled(id)
                        && let Ok(answer) = ended
                        && let Some(aside) = aside(&request, &answer)
                    {
                        asides.lock().unwrap().push(aside);
                    }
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
            next_handed: AtomicUsize::new(HANDED_BASE),
            next_scheduled: AtomicUsize::new(SCHEDULED_BASE),
            generation,
        }
    }

    pub(super) fn submit(&self, request: String, by: By) -> WorkerId {
        let ids = match by {
            By::User => &self.next_id,
            By::Handed => &self.next_handed,
            By::Schedule => &self.next_scheduled,
        };
        let id = ids.fetch_add(1, Ordering::SeqCst);
        self.pending.fetch_add(1, Ordering::SeqCst);
        let generation = self.generation.load(Ordering::SeqCst);
        let _ = self.queue.send((id, request, generation));
        id
    }
}
