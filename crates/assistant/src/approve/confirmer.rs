//! [`VoiceConfirmer`]: a `Confirmer` that asks aloud, wrapping the
//! [`UiConfirmer`] (built only when `control.approve_by` is `voice` or `both`,
//! see [`super::wanted`]).
//!
//! - `voice`: the question is spoken ([`converse`](super::converse)) and shown
//!   as a caption (`UiEvent::Notice` with the question's text) for a helper. No
//!   card and no countdown: nothing on screen can run the step. Unheard (no
//!   speaker, no microphone, STT error) is Skip, with a notice saying why and
//!   `WONT_DO` said if it can be.
//! - `both`: the card goes up as usual (a review's countdown is off, `seconds =
//!   0`) and the question is spoken at the same time. The first answer wins: a
//!   card answer drops the listening at once; a spoken answer withdraws the card
//!   (`UiEvent::DismissCard`). Unheard leaves the card to decide.
//! - **One question at a time.** Extra foreground assistants share the screen
//!   and may ask at once, but every `MicHub` subscriber hears the same audio,
//!   so one "yes" would answer every open question. Spoken questions take
//!   turns (`Floor::turn`, held from the question to its answer, shared with
//!   problem reports' questions); a later one waits, and under `both` its card
//!   is up and answerable meanwhile.
//! - The Stop key (`Floor::stop`, from `Voice::stop`) ends a question being
//!   asked or waiting its turn at once: Stop, nothing more said.
//! - A spoken Stop calls the stop hook (the session sends `UiCommand::StopFrom`,
//!   the Stop key's path: the coordinator's `CancelFlag`, every foreground card,
//!   speech) and plays the `stopped` cue.
//! - Background tasks' steps (`workers::is_background`) go to the card as before;
//!   they are answered by voice through the session interceptor
//!   ([`background_reply`](super::background_reply)).
//! - `reveal`: `question::reveal_question`, normal risk; only a clear yes shows
//!   the app.
//!
//! While a question is asked the [`Floor`] is marked asking; while it listens
//! the floor is open.

use super::dialogue::{Question, Rules, Spoken, converse};
use super::floor::Floor;
use super::hearing::Hearing;
use super::told::Told;
use crate::UiEvent;
use crate::confirm::{Card, UiConfirmer};
use async_trait::async_trait;
use cc_core::Action;
use cc_core::config::ApproveBy;
use cc_core::event::WorkerId;
use cc_core::session::question::WONT_DO;
use cc_core::session::{Ask, Confirmer, Decision};
use cc_core::workers::is_background;
use std::sync::{Arc, OnceLock};

/// Called when the user says "stop" to a question: cancel the turn the way the
/// Stop key does.
pub type StopHook = Arc<dyn Fn() + Send + Sync>;

/// The step a question is about, and whose it is.
type Step<'a> = Option<(WorkerId, &'a Action)>;

/// Shown when a question could not be asked aloud or its answer not heard.
pub const UNHEARD_NOTICE: &str =
    "I couldn't ask you aloud or hear your answer, so I didn't do that step.";

/// Asks approvals aloud (and on the card under `both`).
pub struct VoiceConfirmer {
    cards: Arc<UiConfirmer>,
    ui: async_channel::Sender<UiEvent>,
    hearing: Arc<dyn Hearing>,
    by: ApproveBy,
    rules: Rules,
    floor: Floor,
    on_stop: OnceLock<StopHook>,
    /// What he was told of the step a question is about.
    told: OnceLock<Told>,
}

impl VoiceConfirmer {
    /// Approvals by `by` (`Voice` or `Both`; `Card` is treated as `Both`, never
    /// as card-only), shown through `ui` and on `cards`, spoken through `hearing`.
    /// `floor` is marked while a question is asked; the session shares it with
    /// the voice (its hands-free loop and Stop) and its interceptor.
    pub fn new(
        cards: Arc<UiConfirmer>,
        ui: async_channel::Sender<UiEvent>,
        hearing: Arc<dyn Hearing>,
        by: ApproveBy,
        rules: Rules,
        floor: Floor,
    ) -> Self {
        Self {
            cards,
            ui,
            hearing,
            by,
            rules,
            floor,
            on_stop: OnceLock::new(),
            told: OnceLock::new(),
        }
    }

    /// The floor this confirmer marks while it asks.
    pub fn floor(&self) -> Floor {
        self.floor.clone()
    }

    /// Run `hook` when the user stops the turn by voice.
    pub fn on_stop(&self, hook: StopHook) {
        let _ = self.on_stop.set(hook);
    }

    /// Ask about a step only after `told` has it. Set once.
    pub fn after(&self, told: Told) {
        let _ = self.told.set(told);
    }

    /// The card confirmer underneath.
    pub fn cards(&self) -> &Arc<UiConfirmer> {
        &self.cards
    }

    async fn ask(&self, ask: Ask<'_>) -> Decision {
        if is_background(ask.worker) {
            // Its card waits; the session interceptor takes spoken answers.
            return match ask.reason {
                Some(_) => self.cards.review_step(ask).await,
                None => self.cards.confirm_step(ask).await,
            };
        }
        let q = Question::step(&ask);
        let step = Some((ask.worker, ask.action));
        if self.by == ApproveBy::Voice {
            return self.by_voice(&q, step).await;
        }
        let card = match ask.reason {
            // No countdown: a risky step never runs on its own.
            Some(reason) => {
                self.cards
                    .show_review(ask.worker, ask.action, ask.previous, reason, 0)
                    .await
            }
            None => {
                self.cards
                    .show_confirm(ask.worker, ask.action, ask.previous)
                    .await
            }
        };
        self.race(card, &q, step).await.0
    }

    /// The spoken question, after what is said of its `step` before, and after
    /// any other question has been answered. `None`
    /// when the Stop key ended it (or it was waiting its turn then).
    async fn spoken(&self, q: &Question, step: Step<'_>) -> Option<Spoken> {
        let mut stops = self.floor.stops();
        let asked = async {
            if let (Some(told), Some((worker, action))) = (self.told.get(), step) {
                told.step(worker, action).await;
            }
            let _turn = self.floor.turn().await;
            let _asking = self.floor.asking();
            converse(self.hearing.as_ref(), q, &self.rules, &self.floor).await
        };
        tokio::select! {
            biased;
            () = stops.stopped() => {
                tracing::info!("spoken approval: ended by the Stop key");
                None
            }
            s = asked => Some(s),
        }
    }

    /// `voice`: a caption for a helper, the spoken question, and its answer.
    /// Unheard is Skip.
    async fn by_voice(&self, q: &Question, step: Step<'_>) -> Decision {
        let _ = self.ui.send(UiEvent::Notice(q.text.clone())).await;
        match self.spoken(q, step).await {
            // The Stop key has already stopped the turn.
            None => Decision::Stop,
            Some(Spoken::Answered(d)) => self.decided(d),
            Some(Spoken::Unheard) => {
                let _ = self.ui.send(UiEvent::Notice(UNHEARD_NOTICE.into())).await;
                // Said if it can be: the speaker may be what failed.
                self.hearing.say(WONT_DO).await;
                Decision::Skip
            }
        }
    }

    /// `both`: the card that is up and the spoken question race. A card answer
    /// drops the listening; a spoken answer withdraws the card. Unheard leaves
    /// the card to decide. Also says whether the card's button answered (the
    /// card is then still up if its kind stays up after an answer).
    async fn race(&self, card: Card, q: &Question, step: Step<'_>) -> (Decision, bool) {
        let id = card.id;
        let pressed = card.answer();
        tokio::pin!(pressed);
        let first = tokio::select! {
            d = &mut pressed => Err(d),
            s = self.spoken(q, step) => Ok(s),
        };
        match first {
            Err(pressed) => (pressed, true),
            Ok(Some(Spoken::Answered(d))) => {
                self.cards.withdraw(id).await;
                (self.decided(d), false)
            }
            Ok(Some(Spoken::Unheard)) => (pressed.await, true),
            Ok(None) => {
                self.cards.withdraw(id).await;
                (Decision::Stop, false)
            }
        }
    }

    /// A spoken answer: a Stop cancels the whole turn the Stop key's way.
    fn decided(&self, d: Decision) -> Decision {
        if d == Decision::Stop {
            tracing::info!("spoken approval: stopped by voice");
            if let Some(hook) = self.on_stop.get() {
                hook();
            }
            self.hearing.stopped();
        }
        d
    }
}

#[async_trait]
impl Confirmer for VoiceConfirmer {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision {
        self.confirm_step(Ask::new(worker, action, None, None))
            .await
    }

    async fn review(&self, worker: WorkerId, action: &Action, reason: &str) -> Decision {
        self.review_step(Ask::new(worker, action, None, Some(reason)))
            .await
    }

    async fn confirm_step(&self, ask: Ask<'_>) -> Decision {
        self.ask(ask).await
    }

    async fn review_step(&self, ask: Ask<'_>) -> Decision {
        self.ask(ask).await
    }

    async fn before_input(&self, worker: WorkerId, action: &Action, pause: std::time::Duration) {
        self.cards.before_input(worker, action, pause).await;
    }

    fn step_timed(&self, worker: WorkerId, times: &cc_core::timing::StepTimes) {
        self.cards.step_timed(worker, times);
    }

    async fn reveal(&self, worker: WorkerId, app: &str) -> bool {
        if is_background(worker) {
            return self.cards.reveal(worker, app).await;
        }
        let q = Question::reveal(app);
        if self.by == ApproveBy::Voice {
            return self.by_voice(&q, None).await == Decision::Run;
        }
        let card = self.cards.show_reveal(worker, app).await;
        let id = card.id;
        let (decision, by_card) = self.race(card, &q, None).await;
        if by_card {
            // A reveal card stays up after its answer (as in `UiConfirmer::reveal`).
            self.cards.withdraw(id).await;
        }
        decision == Decision::Run
    }
}
