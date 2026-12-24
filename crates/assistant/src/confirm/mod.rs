//! Confirmers: the panel and overlay (through `UiEvent`s), and a terminal prompt
//! for `<app> ask`.

use crate::voice::{Hush, SilenceOnDrop};
use crate::{ConfirmId, UiEvent};
use async_trait::async_trait;
use cc_core::Action;
use cc_core::action::about::{About, Place, about};
use cc_core::event::WorkerId;
use cc_core::session::{Ask, Confirmer, Decision};
use cc_core::workers::is_background;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::oneshot;

mod card;
mod text;

pub use card::Card;
pub use text::{PEEK_HINT, Peek, ReviewText, review_text};

/// Sends a request to the panel and waits for the button press.
pub struct UiConfirmer {
    ui: async_channel::Sender<UiEvent>,
    /// A foreground review's countdown; 0: it waits for an answer.
    review_seconds: u32,
    next: AtomicU64,
    pending: Mutex<HashMap<ConfirmId, Pending>>,
    /// Called as a background task's review or confirm card goes up (the daemon asks aloud).
    on_background_review: OnceLock<ReviewHook>,
    /// With `voice.narrate_steps`: unasked steps wait for their announcement.
    step_cues: OnceLock<Arc<crate::narrate::cue::StepCues>>,
    /// The foreground turn's clock, told each step's time (`turn timing:`).
    turn_clock: OnceLock<crate::timing::TurnClock>,
    /// Where a background step happens (the back desk's page or app).
    place: OnceLock<Arc<dyn PlaceSource>>,
    /// `UiEvent::BackgroundWaiting(true)` was sent and not yet its `false`.
    /// Changed only with `pending` locked, so each is sent once.
    waiting_told: AtomicBool,
}

/// Where a background task's step happens, as far as the task knows it (the
/// back desk's current page's site, or the app it opened). Asked as a
/// background card goes up, before `step` (after `previous`) runs; `None`
/// when it is not known to be current.
#[async_trait]
pub trait PlaceSource: Send + Sync {
    async fn place(&self, step: &Action, previous: Option<&Action>) -> Option<Place>;
}

/// A question waiting for its answer.
struct Pending {
    worker: WorkerId,
    tx: oneshot::Sender<Decision>,
    /// A background question's speech: silenced as it is answered, by any
    /// route (`voice::hush`).
    hush: Option<Hush>,
    /// A background card's step (review or confirm), the one before it and what it is for, so
    /// a spoken answer can be checked against that step's own words and risk
    /// (and "what is it" says its content).
    step: Option<(Action, Option<Action>, About)>,
}

/// See [`UiConfirmer::on_background_review`]: the step, the step before it
/// and what it is for (`question::background_review_question` of the three),
/// and the question's [`Hush`]: speak it with `Voice::ask_until`, so it stops
/// the moment the question is answered.
pub type ReviewHook = Arc<dyn Fn(&Action, Option<&Action>, &About, &Hush) + Send + Sync>;

/// What to ask aloud when a background step waits for approval: the model's own
/// question (`say`), or one built from the step's description. The wording lives
/// in `cc_core::session::question` with the other spoken questions.
pub fn review_question(action: &Action) -> String {
    cc_core::session::question::background_question(action)
}

impl UiConfirmer {
    pub fn new(ui: async_channel::Sender<UiEvent>, review_seconds: u32) -> Self {
        Self {
            ui,
            review_seconds: review_seconds.max(1),
            next: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
            on_background_review: OnceLock::new(),
            step_cues: OnceLock::new(),
            turn_clock: OnceLock::new(),
            place: OnceLock::new(),
            waiting_told: AtomicBool::new(false),
        }
    }

    /// Ask `source` where each background step happens (its card and spoken
    /// question say so). Set once.
    pub fn with_place(&self, source: Arc<dyn PlaceSource>) {
        let _ = self.place.set(source);
    }

    /// Let each step the agent runs unasked wait for its announcement to start
    /// (`voice.narrate_steps`, [`crate::narrate::cue`]). Set once.
    pub fn with_step_cues(&self, cues: Arc<crate::narrate::cue::StepCues>) {
        let _ = self.step_cues.set(cues);
    }

    /// Tell `clock` each foreground step's time. Set once.
    pub fn with_turn_clock(&self, clock: crate::timing::TurnClock) {
        let _ = self.turn_clock.set(clock);
    }

    /// Like [`new`](Self::new), but a foreground review card never counts down:
    /// it waits for a button like every other card (spoken approvals asked for
    /// in a live voice session, where risky steps must never run on their own).
    pub fn without_countdown(ui: async_channel::Sender<UiEvent>) -> Self {
        Self {
            review_seconds: 0,
            ..Self::new(ui, 1)
        }
    }

    /// Run `hook` whenever a background task's step waits for approval.
    pub fn on_background_review(&self, hook: ReviewHook) {
        let _ = self.on_background_review.set(hook);
    }

    /// The background review waiting for an answer, if exactly one is (so a spoken
    /// "yes" can only mean that one).
    pub fn only_background_review(&self) -> Option<ConfirmId> {
        self.only_background_step().map(|(id, ..)| id)
    }

    /// Whether any background step waits for its answer (on its card, and
    /// perhaps asked aloud).
    pub fn background_waiting(&self) -> bool {
        let pending = self.pending.lock().unwrap();
        pending.values().any(|p| is_background(p.worker))
    }

    /// Whether a foreground step waits on its card ("still working" would be
    /// wrong then: the user is being asked).
    pub fn foreground_waiting(&self) -> bool {
        let pending = self.pending.lock().unwrap();
        pending.values().any(|p| !is_background(p.worker))
    }

    /// [`only_background_review`](Self::only_background_review), with its step,
    /// the step before it and what it is for (`None` for a question that is not
    /// about a step).
    pub fn only_background_step(&self) -> Option<(ConfirmId, Action, Option<Action>, About)> {
        let pending = self.pending.lock().unwrap();
        let mut waiting = pending.iter().filter(|(_, p)| is_background(p.worker));
        match (waiting.next(), waiting.next()) {
            (Some((id, p)), None) => {
                let (action, previous, about) = p.step.clone()?;
                Some((*id, action, previous, about))
            }
            _ => None,
        }
    }

    /// Deliver the user's answer. Its question falls silent at once, and its
    /// card is gone wherever it is shown.
    pub fn answer(&self, id: ConfirmId, decision: Decision) {
        let answered = self.pending.lock().unwrap().remove(&id);
        if let Some(p) = answered {
            self.settle(id, p, decision);
        }
    }

    /// `question` got its answer.
    fn settle(&self, id: ConfirmId, question: Pending, decision: Decision) {
        question.silence();
        let _ = self.ui.try_send(UiEvent::DismissCard(id));
        let _ = question.tx.send(decision);
    }

    /// The hush of the background question `id` (its repeats and "what is
    /// it" are spoken with it), while it waits.
    pub fn background_hush(&self, id: ConfirmId) -> Option<Hush> {
        self.pending.lock().unwrap().get(&id)?.hush.clone()
    }

    /// Answer `Stop` to every foreground request (Stop button / hotkey). Background
    /// tasks wait on: they never touch the user's screen.
    pub fn stop_all(&self) {
        self.stop_where(|w| !is_background(w));
    }

    /// Answer `Stop` to the background task's requests.
    pub fn stop_background(&self) {
        self.stop_where(is_background);
    }

    fn stop_where(&self, pick: impl Fn(WorkerId) -> bool) {
        let mut pending = self.pending.lock().unwrap();
        let ids: Vec<ConfirmId> = pending
            .iter()
            .filter(|(_, p)| pick(p.worker))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(p) = pending.remove(&id) {
                self.settle(id, p, Decision::Stop);
            }
        }
    }
}

impl Pending {
    fn silence(&self) {
        if let Some(h) = &self.hush {
            h.silence();
        }
    }
}

impl UiConfirmer {
    /// Register a question, send its card and return at once. If the card
    /// cannot be sent the question is forgotten and its answer is `Stop`.
    async fn show(
        &self,
        worker: WorkerId,
        step: Option<(Action, Option<Action>, About)>,
        hush: Option<Hush>,
        event: impl FnOnce(ConfirmId) -> UiEvent,
    ) -> Card {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        let first_wait = {
            let mut pending = self.pending.lock().unwrap();
            pending.insert(
                id,
                Pending {
                    worker,
                    tx,
                    step,
                    hush,
                },
            );
            is_background(worker) && !self.waiting_told.swap(true, Ordering::SeqCst)
        };
        if first_wait {
            let _ = self.ui.send(UiEvent::BackgroundWaiting(true)).await;
        }
        if self.ui.send(event(id)).await.is_err()
            && let Some(p) = self.pending.lock().unwrap().remove(&id)
        {
            p.silence();
        }
        Card::new(id, rx)
    }

    /// After a background question went away: when none is left, say once
    /// that no background task waits any more.
    pub(super) async fn background_settled(&self) {
        let ended = {
            let pending = self.pending.lock().unwrap();
            !pending.values().any(|p| is_background(p.worker))
                && self.waiting_told.swap(false, Ordering::SeqCst)
        };
        if ended {
            let _ = self.ui.send(UiEvent::BackgroundWaiting(false)).await;
        }
    }

    /// A confirm card (`reason: None`) or a review card: a background task's
    /// waits for the user (and is announced), a foreground review counts down
    /// from `review_seconds` (or waits too,
    /// [`without_countdown`](Self::without_countdown)). Either says what it
    /// is for ([`About`]; a background step's with its place).
    async fn card_for(
        &self,
        worker: WorkerId,
        action: &Action,
        previous: Option<&Action>,
        reason: Option<&str>,
    ) -> Decision {
        let background = is_background(worker);
        // Where it happens: only a background task's (the back desk's page is
        // not the user's).
        let place = match self.place.get() {
            Some(source) if background => source.place(action, previous).await,
            _ => None,
        };
        let about = about(action, previous, place);
        // Its spoken question stops as it is answered, or as this step goes
        // away unanswered (its task stopped or superseded).
        let hush = background.then(Hush::new);
        let _silenced = hush.clone().map(SilenceOnDrop);
        // A background task's step waits for the user, however long it takes.
        let seconds = if let Some(h) = &hush {
            if let Some(hook) = self.on_background_review.get() {
                hook(action, previous, &about, h);
            }
            0
        } else {
            self.review_seconds
        };
        let step = background.then(|| (action.clone(), previous.cloned(), about.clone()));
        let decision = self
            .show(worker, step, hush, |id| match reason {
                Some(reason) => UiEvent::Review {
                    id,
                    worker,
                    action: action.clone(),
                    reason: reason.to_string(),
                    seconds,
                    about,
                },
                None => UiEvent::Confirm {
                    id,
                    worker,
                    action: action.clone(),
                    about,
                },
            })
            .await
            .answer()
            .await;
        self.background_settled().await;
        decision
    }
}

#[async_trait]
impl Confirmer for UiConfirmer {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision {
        self.card_for(worker, action, None, None).await
    }

    async fn review(&self, worker: WorkerId, action: &Action, reason: &str) -> Decision {
        self.card_for(worker, action, None, Some(reason)).await
    }

    /// Like `confirm`, keeping the step before it (what an Enter submits) and,
    /// for a background step, its place and a spoken answer.
    async fn confirm_step(&self, ask: Ask<'_>) -> Decision {
        self.card_for(ask.worker, ask.action, ask.previous, None)
            .await
    }

    /// The pace's pause, or longer while the step's announcement is still to
    /// start (`voice.narrate_steps`).
    async fn before_input(&self, worker: WorkerId, _action: &Action, pause: std::time::Duration) {
        match self.step_cues.get() {
            Some(cues) => cues.before_input(worker, pause).await,
            None => tokio::time::sleep(pause).await,
        }
    }

    /// Only the foreground assistant's turns are timed.
    fn step_timed(&self, worker: WorkerId, times: &cc_core::timing::StepTimes) {
        if worker == 0
            && let Some(clock) = self.turn_clock.get()
        {
            clock.step(times);
        }
    }

    /// Like `review`, keeping the step before it for a spoken answer to a
    /// background step ([`UiConfirmer::only_background_step`]).
    async fn review_step(&self, ask: Ask<'_>) -> Decision {
        let reason = ask.reason.unwrap_or_default();
        self.card_for(ask.worker, ask.action, ask.previous, Some(reason))
            .await
    }

    /// A card with "Allow once" and "Keep hidden". Its buttons come back like a
    /// background approval card's (`approve` / `skip`); Stop keeps the app hidden.
    async fn reveal(&self, worker: WorkerId, app: &str) -> bool {
        let card = self.show_reveal(worker, app).await;
        // Any answer takes the card down (`settle`).
        let decision = card.answer().await;
        self.background_settled().await;
        decision == Decision::Run
    }
}

/// Buttons on the "show this hidden app?" card.
pub const REVEAL_BUTTONS: [&str; 2] = ["approve=Allow once", "skip=Keep hidden"];

/// Title and text of the "show this hidden app?" card.
pub fn reveal_card(app: &str) -> (String, String) {
    (
        format!("{app} is hidden"),
        format!("The assistant needs {app} for this request. Show it until the request is done?"),
    )
}

/// `[r]un / [s]kip / s[t]op` prompt on the terminal.
pub struct TerminalConfirmer;

#[async_trait]
impl Confirmer for TerminalConfirmer {
    async fn confirm(&self, _: WorkerId, action: &Action) -> Decision {
        let label = action.label();
        tokio::task::spawn_blocking(move || {
            use std::io::Write;
            eprint!("Allow: {label}?  [Enter/r = run, s = skip, t = stop] ");
            let _ = std::io::stderr().flush();
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line).is_err() {
                return Decision::Stop;
            }
            match line.trim().to_ascii_lowercase().as_str() {
                "" | "r" | "y" | "run" | "yes" => Decision::Run,
                "s" | "skip" => Decision::Skip,
                _ => Decision::Stop,
            }
        })
        .await
        .unwrap_or(Decision::Stop)
    }

    async fn reveal(&self, _: WorkerId, app: &str) -> bool {
        let app = app.to_string();
        tokio::task::spawn_blocking(move || {
            use std::io::Write;
            eprint!("{app} is hidden. Show it to the assistant for this request?  [y/N] ");
            let _ = std::io::stderr().flush();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).is_ok()
                && matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
        })
        .await
        .unwrap_or(false)
    }
}

#[cfg(test)]
mod about_tests;
#[cfg(test)]
mod hush_tests;
#[cfg(test)]
mod tests;
