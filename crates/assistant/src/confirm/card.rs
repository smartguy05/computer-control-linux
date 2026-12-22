//! Cards that are put up and raced against a spoken answer.

use super::{REVEAL_BUTTONS, UiConfirmer, reveal_card};
use crate::{ConfirmId, UiEvent};
use cc_core::Action;
use cc_core::event::WorkerId;
use cc_core::session::Decision;
use tokio::sync::oneshot;

/// A card that is up and waiting, from [`UiConfirmer::show_confirm`],
/// [`show_review`](UiConfirmer::show_review) or
/// [`show_reveal`](UiConfirmer::show_reveal): its id, and the answer to await.
/// A spoken answer that wins takes it down with [`UiConfirmer::withdraw`].
pub struct Card {
    pub id: ConfirmId,
    answer: oneshot::Receiver<Decision>,
}

impl Card {
    pub(super) fn new(id: ConfirmId, answer: oneshot::Receiver<Decision>) -> Self {
        Self { id, answer }
    }

    /// The button pressed (`Stop` if the card went away unanswered).
    pub async fn answer(self) -> Decision {
        self.answer.await.unwrap_or(Decision::Stop)
    }
}

/// Cards that can be raced against a spoken answer (`approve::VoiceConfirmer`
/// under `approve_by = "both"`).
impl UiConfirmer {
    /// Put up the confirm card for `action` (after `previous`) and return at
    /// once.
    pub async fn show_confirm(
        &self,
        worker: WorkerId,
        action: &Action,
        previous: Option<&Action>,
    ) -> Card {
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
        if let Some(p) = self.pending.lock().unwrap().remove(&id) {
            p.silence();
        }
        let _ = self.ui.send(UiEvent::DismissCard(id)).await;
        self.background_settled().await;
    }
}
