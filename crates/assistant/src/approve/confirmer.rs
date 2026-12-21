//! [`VoiceConfirmer`]: a `Confirmer` that asks aloud, wrapping the
//! [`UiConfirmer`] (built only when `control.approve_by` is `voice` or `both`,
//! see [`super::wanted`]).
//!
//! - `voice`: the question is spoken ([`converse`](super::converse)) and shown
//!   as a caption (`UiEvent::Notice` with the question's text) for a helper. No
//!   card and no countdown: nothing on screen can run the step. Unheard (no
//!   speaker, no microphone, STT error) is Skip, with `WONT_DO` said if it can be.
//! - `both`: the card goes up as usual (a review's countdown is off, `seconds =
//!   0`) and the question is spoken at the same time. The first answer wins: a
//!   card answer drops the listening at once; a spoken answer withdraws the card
//!   (`UiEvent::DismissCard`). Unheard leaves the card to decide.
//! - A spoken Stop calls the stop hook (the session sends `UiCommand::StopAll`,
//!   the Stop key's path: the coordinator's `CancelFlag`, every foreground card,
//!   speech) and plays the `stopped` cue.
//! - Background tasks' steps (`workers::is_background`) go to the card as before;
//!   they are answered by voice through the session interceptor
//!   ([`background_reply`](super::background_reply)).
//! - `reveal`: `question::reveal_question`, normal risk; only a clear yes shows
//!   the app.
//!
//! While a question is open its [`Floor`] is open.

use super::dialogue::Rules;
use super::floor::Floor;
use super::hearing::Hearing;
use crate::UiEvent;
use crate::confirm::UiConfirmer;
use async_trait::async_trait;
use cc_core::Action;
use cc_core::config::ApproveBy;
use cc_core::event::WorkerId;
use cc_core::session::{Ask, Confirmer, Decision};
use std::sync::{Arc, OnceLock};

/// Called when the user says "stop" to a question: cancel the turn the way the
/// Stop key does.
pub type StopHook = Arc<dyn Fn() + Send + Sync>;

/// Asks approvals aloud (and on the card under `both`).
pub struct VoiceConfirmer {
    cards: Arc<UiConfirmer>,
    ui: async_channel::Sender<UiEvent>,
    hearing: Arc<dyn Hearing>,
    by: ApproveBy,
    rules: Rules,
    floor: Floor,
    on_stop: OnceLock<StopHook>,
}

impl VoiceConfirmer {
    /// Approvals by `by` (`Voice` or `Both`; `Card` is treated as `Both`, never
    /// as card-only), shown through `ui` and on `cards`, spoken through `hearing`.
    /// `floor` is opened while a question is asked; the session shares it with
    /// the voice's hands-free loop and its interceptor.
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
        }
    }

    /// The floor this confirmer opens while it asks.
    pub fn floor(&self) -> Floor {
        self.floor.clone()
    }

    /// Run `hook` when the user stops the turn by voice.
    pub fn on_stop(&self, hook: StopHook) {
        let _ = self.on_stop.set(hook);
    }

    /// The card confirmer underneath.
    pub fn cards(&self) -> &Arc<UiConfirmer> {
        &self.cards
    }

    async fn ask(&self, ask: Ask<'_>) -> Decision {
        let _ = (
            &ask,
            &self.ui,
            &self.hearing,
            self.by,
            &self.rules,
            &self.on_stop,
        );
        todo!("VoiceConfirmer::ask")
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

    async fn reveal(&self, worker: WorkerId, app: &str) -> bool {
        let _ = (worker, app);
        todo!("VoiceConfirmer::reveal")
    }
}
