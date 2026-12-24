//! The back desk's queue: background tasks, one at a time, each on a fresh
//! agent, numbered by who worded them.

use super::chosen::Chosen;
use super::telling::Told;
use super::{AgentFactory, Asked, BACKGROUND_BASE, HANDED_BASE, SCHEDULED_BASE, is_scheduled};
use crate::action::risk::Consent;
use crate::event::{AgentEvent, WorkerId};
use crate::session::{CancelFlag, Carried, Exchange, History};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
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

/// A background task that ended by asking him something, for the assistant he
/// talks to: so his answer means something to it. `request` may be the
/// model's words, and the question may come from a page.
pub(super) struct Aside {
    request: String,
    question: String,
    /// What he allowed the task.
    consent: Consent,
    /// `request` is his own; the assistant chose the background for it.
    chosen: bool,
    ended: Instant,
}

/// A task waiting on the queue.
struct Task {
    id: WorkerId,
    request: String,
    /// What he allowed it, when `request` is not in his own words.
    consent: Option<Consent>,
    generation: u64,
    /// The turn that handed it over has said so.
    told: Told,
}

pub(super) type Asides = Arc<Mutex<Vec<Aside>>>;

/// Longest question kept for that, in words.
const ASIDE_WORDS: usize = 40;
/// An older question is dropped: he has moved on.
const ASIDE_FOR: Duration = Duration::from_secs(30 * 60);

impl Aside {
    /// What to keep when a background task for `request` ended with `answer`:
    /// only when it asks him something, and only that sentence.
    fn of(request: &str, consent: Consent, chosen: bool, answer: &str) -> Option<Self> {
        let question = crate::spoken::question(answer)?;
        let cut: Vec<&str> = question.split_whitespace().collect();
        let start = cut.len().saturating_sub(ASIDE_WORDS);
        Some(Self {
            request: request.to_string(),
            question: cut[start..].join(" "),
            consent,
            chosen,
            ended: Instant::now(),
        })
    }

    /// Put it into `history`, unless it is too old at `now`.
    fn tell(self, history: &mut History, now: Instant) {
        if now.saturating_duration_since(self.ended) <= ASIDE_FOR {
            let task = format!("In the background: {}", self.request);
            let exchange = if self.chosen {
                let task = Carried {
                    text: self.request,
                    consent: self.consent,
                };
                Exchange::from_chosen(task, &self.question, self.ended)
            } else {
                Exchange::from_background(&self.question, self.consent, self.ended)
            };
            history.push(&task, &self.question, exchange);
        }
    }
}

/// Move what is waiting into `history`.
pub(super) fn tell(asides: &Asides, history: &mut History) {
    for aside in asides.lock().unwrap().drain(..) {
        aside.tell(history, Instant::now());
    }
}

/// The back desk's queue. Tasks run one at a time, each on a fresh agent.
pub(super) struct Background {
    queue: UnboundedSender<Task>,
    pub(super) cancel: CancelFlag,
    /// The task running now (0 = none).
    pub(super) current: Arc<AtomicUsize>,
    /// Tasks submitted and not finished yet (running or queued).
    pub(super) pending: Arc<AtomicUsize>,
    next_id: AtomicUsize,
    next_handed: AtomicUsize,
    next_scheduled: AtomicUsize,
    /// The tasks the assistant chose the background for.
    pub(super) chosen: Arc<Mutex<Chosen>>,
    /// Bumped by [`Coordinator::cancel_background`] so queued tasks are dropped.
    pub(super) generation: Arc<AtomicU64>,
}

impl Background {
    pub(super) fn start(
        factory: AgentFactory,
        events: UnboundedSender<AgentEvent>,
        asides: Asides,
    ) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<Task>();
        let cancel = CancelFlag::new();
        let current = Arc::new(AtomicUsize::new(0));
        let pending = Arc::new(AtomicUsize::new(0));
        let generation = Arc::new(AtomicU64::new(0));
        let chosen = Arc::new(Mutex::new(Chosen::default()));
        let (c, cur, pend, gen_now, picked) = (
            cancel.clone(),
            current.clone(),
            pending.clone(),
            generation.clone(),
            chosen.clone(),
        );
        tokio::spawn(async move {
            while let Some(task) = rx.recv().await {
                let Task {
                    id,
                    request,
                    consent,
                    generation,
                    told,
                } = task;
                // Before the checks: it may be taken back meanwhile.
                told.wait().await;
                {
                    // With the list, so `take` either finds it waiting or stops it.
                    let mut picked = picked.lock().unwrap();
                    // Brought to his screen while it waited (counted already).
                    if picked.was_taken(id) {
                        continue;
                    }
                    if generation != gen_now.load(Ordering::SeqCst) {
                        picked.end(id, true);
                        pend.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                    c.reset();
                    cur.store(id, Ordering::SeqCst);
                }
                {
                    let mut agent = factory();
                    let consent =
                        consent.unwrap_or_else(|| Asked::new(id, &request, &[], &[]).consent());
                    let ended = agent.run_task(id, &request, consent, &events, &c).await;
                    let (chosen, stopped) = {
                        let mut picked = picked.lock().unwrap();
                        (picked.end(id, ended.is_ok()), picked.is_called_off(id))
                    };
                    if !is_scheduled(id)
                        && !stopped
                        && let Ok(answer) = ended
                        && let Some(aside) = Aside::of(&request, consent, chosen, &answer)
                    {
                        // Not when he stopped it as it ended (`stop`).
                        let mut asides = asides.lock().unwrap();
                        if generation == gen_now.load(Ordering::SeqCst) {
                            asides.push(aside);
                        }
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
            chosen,
            generation,
        }
    }

    /// The next id of each kind of task ([`Background::stop_all`]).
    pub(super) fn next_ids(&self) -> [WorkerId; 3] {
        [&self.next_id, &self.next_handed, &self.next_scheduled].map(|n| n.load(Ordering::SeqCst))
    }

    /// `consent`: what he allowed it, when `request` is not in his own words.
    pub(super) fn submit(&self, request: String, by: By, consent: Option<Consent>) -> WorkerId {
        self.enqueue(request, by, consent, |_, _| {})
    }

    /// [`submit`](Self::submit), after `note` was told its id. Numbered and
    /// sent with the list held (see [`Background::stop_all`]).
    pub(super) fn enqueue(
        &self,
        request: String,
        by: By,
        consent: Option<Consent>,
        note: impl FnOnce(&mut Chosen, WorkerId),
    ) -> WorkerId {
        let ids = match by {
            By::User => &self.next_id,
            By::Handed => &self.next_handed,
            By::Schedule => &self.next_scheduled,
        };
        let mut chosen = self.chosen.lock().unwrap();
        let id = ids.fetch_add(1, Ordering::SeqCst);
        note(&mut chosen, id);
        chosen.list(id, &request);
        self.pending.fetch_add(1, Ordering::SeqCst);
        let _ = self.queue.send(Task {
            id,
            request,
            consent,
            generation: self.generation.load(Ordering::SeqCst),
            told: Told::of(id),
        });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_s_question_is_no_word_of_his_and_expires() {
        let aside = || {
            let answer = "I read ten. Do you want more results?";
            Aside::of("find reviews", Consent::default(), false, answer).unwrap()
        };
        let mut h = History::default();
        let asked = aside();
        let ended = asked.ended;
        asked.tell(&mut h, ended);
        assert_eq!(h.turns()[0].text, "In the background: find reviews");
        assert_eq!(h.turns()[1].text, "Do you want more results?");
        let wants = |said: &str, wait: u64| {
            let at = ended + Duration::from_secs(wait);
            Asked::at(0, said, &[], h.exchanges(), at).wants_background()
        };
        assert!(wants("yes", 5), "his answer continues that task");
        assert!(!wants("summarize this page", 5));
        assert!(!wants("no", 5));
        assert!(!wants("yes, but not in the background", 5));
        assert!(!wants("yes", 3600), "too long ago");
        let mut late = History::default();
        aside().tell(&mut late, ended + ASIDE_FOR * 2);
        assert!(late.turns().is_empty());
        assert!(Aside::of("x", Consent::default(), false, "I found ten.").is_none());
    }
}
