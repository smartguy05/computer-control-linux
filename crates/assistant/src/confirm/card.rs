//! Cards that are put up and raced against a spoken answer.

use super::UiConfirmer;
use crate::ConfirmId;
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
    /// The button pressed (`Stop` if the card went away unanswered).
    pub async fn answer(self) -> Decision {
        drop(self.answer);
        todo!("Card::answer")
    }
}

/// Cards that can be raced against a spoken answer (`approve::VoiceConfirmer`
/// under `approve_by = "both"`).
impl UiConfirmer {
    /// Put up the confirm card for `action` and return at once.
    pub async fn show_confirm(&self, worker: WorkerId, action: &Action) -> Card {
        let _ = (worker, action);
        todo!("UiConfirmer::show_confirm")
    }

    /// Put up the review card for `action`, counting down from `seconds` (0:
    /// it waits and never runs on its own), and return at once.
    pub async fn show_review(
        &self,
        worker: WorkerId,
        action: &Action,
        reason: &str,
        seconds: u32,
    ) -> Card {
        let _ = (worker, action, reason, seconds);
        todo!("UiConfirmer::show_review")
    }

    /// Put up the "show this hidden app?" card and return at once. Its answer is
    /// `Run` for "Allow once".
    pub async fn show_reveal(&self, worker: WorkerId, app: &str) -> Card {
        let _ = (worker, app);
        todo!("UiConfirmer::show_reveal")
    }

    /// The question `id` was answered another way: forget it (a later button
    /// press does nothing) and take its card down (`UiEvent::DismissCard`).
    pub async fn withdraw(&self, id: ConfirmId) {
        let _ = id;
        todo!("UiConfirmer::withdraw")
    }
}
