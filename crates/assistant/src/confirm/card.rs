//! Cards that are put up and raced against a spoken answer.

use super::board::Board;
use super::{REVEAL_BUTTONS, UiConfirmer, reveal_card};
use crate::{ConfirmId, UiEvent};
use cc_core::Action;
use cc_core::event::WorkerId;
use cc_core::session::Decision;
use std::sync::Arc;
use tokio::sync::oneshot;

/// A card that is up and waiting, from [`UiConfirmer::show_confirm`],
/// [`show_review`](UiConfirmer::show_review) or
/// [`show_reveal`](UiConfirmer::show_reveal): its id, and the answer to await.
/// A spoken answer that wins takes it down with [`UiConfirmer::withdraw`].
/// Dropped unanswered (its turn was stopped), it is taken down too.
pub struct Card {
    pub id: ConfirmId,
    answer: oneshot::Receiver<Decision>,
    board: Arc<Board>,
}

impl Drop for Card {
    fn drop(&mut self) {
        self.board.abandon(self.id);
    }
}

impl Card {
    pub(super) fn new(
        id: ConfirmId,
        answer: oneshot::Receiver<Decision>,
        board: Arc<Board>,
    ) -> Self {
        Self { id, answer, board }
    }

    /// The button pressed (`Stop` if the card went away unanswered).
    pub async fn answer(mut self) -> Decision {
        (&mut self.answer).await.unwrap_or(Decision::Stop)
    }
}

/// Cards that can be raced against a spoken answer (`approve::VoiceConfirmer`
/// under `approve_by = "both"`).
impl UiConfirmer {
    /// Put a foreground step's card up only after `told` has the step. Set once.
    pub fn after(&self, told: crate::approve::Told) {
        let _ = self.told.set(told);
    }

    /// Wait until the UI had every event before this step: the end of the turn
    /// before it, told late, would take this card down. Not for a background
    /// step, whose card no turn's end takes.
    pub(super) async fn after_told(&self, worker: WorkerId, action: &Action) {
        if let Some(told) = self.told.get()
            && !cc_core::workers::is_background(worker)
        {
            told.step(worker, action).await;
        }
    }

    /// Put up the confirm card for `action` (after `previous`) and return at
    /// once.
    pub async fn show_confirm(
        &self,
        worker: WorkerId,
        action: &Action,
        previous: Option<&Action>,
    ) -> Card {
        self.after_told(worker, action).await;
        let about = cc_core::action::about::about(action, previous, None);
        self.show(worker, None, None, |id| UiEvent::Confirm {
            id,
            worker,
            action: action.clone(),
            about,
        })
        .await
    }

    /// Put up the review card for `action` (after `previous`), counting down
    /// from `seconds` (0: it waits and never runs on its own), and return at
    /// once.
    pub async fn show_review(
        &self,
        worker: WorkerId,
        action: &Action,
        previous: Option<&Action>,
        reason: &str,
        seconds: u32,
    ) -> Card {
        self.after_told(worker, action).await;
        let about = cc_core::action::about::about(action, previous, None);
        self.show(worker, None, None, |id| UiEvent::Review {
            id,
            worker,
            action: action.clone(),
            reason: reason.to_string(),
            seconds,
            about,
        })
        .await
    }

    /// Put up the "show this hidden app?" card and return at once. Its answer is
    /// `Run` for "Allow once".
    pub async fn show_reveal(&self, worker: WorkerId, app: &str) -> Card {
        let (title, summary) = reveal_card(app);
        self.show(worker, None, None, |id| UiEvent::HandOff {
            id,
            title,
            summary,
            buttons: REVEAL_BUTTONS.iter().map(|b| b.to_string()).collect(),
        })
        .await
    }

    /// The question `id` was answered another way: forget it (a later button
    /// press does nothing) and take its card down (`UiEvent::DismissCard`).
    pub async fn withdraw(&self, id: ConfirmId) {
        // Dropping the sender: the card's own answer becomes `Stop`.
        if let Some(p) = self.board.remove(id) {
            p.silence();
        }
        let _ = self.ui.send(UiEvent::DismissCard(id)).await;
        self.board.background_settled();
    }
}
