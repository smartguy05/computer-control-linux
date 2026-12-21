//! How a report's questions are put to the user, and their yes read:
//!
//! - With a voice (the session's own, or `Parts::hearing` in tests), aloud
//!   through `approve::converse` ([`agree`]), whatever `control.approve_by`
//!   says: this is consent to send data off the machine. The approval floor is
//!   marked as asking for the whole exchange, so nothing said meanwhile becomes
//!   a request.
//! - With the voice off, a card (`UiEvent::HandOff` with `SEND_BUTTON` /
//!   `SKIP_BUTTON`, answered by `UiCommand::Card`), and a notification when
//!   the overlay cannot show cards. Dismissed, timed out or anything but
//!   "send": no.
//!
//! The only inputs are the user's microphone after the question and the
//! card's buttons; nothing the model writes reaches here.

use super::ask::{SEND_BUTTON, agree};
use crate::approve::{Floor, Hearing, Question, Rules};
use crate::voice::Voice;
use crate::{Notifier, UiEvent};
use cc_core::session::question::WONT_DO;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;

/// The picture card's buttons.
pub const PICTURE_BUTTONS: [&str; 2] = ["send=Include it", "skip=Text only"];

/// Report cards' ids: below the hand-offs' (`1 << 40`), far above approvals'.
pub const CARD_BASE: u64 = 1 << 39;
const CARD_END: u64 = 1 << 40;

/// How long a card waits for its answer before it counts as no.
const CARD_WAIT: Duration = Duration::from_secs(5 * 60);

/// Where the questions go.
pub(crate) struct Consent {
    /// Aloud, when there is a voice.
    pub hearing: Option<Arc<dyn Hearing>>,
    pub rules: Rules,
    pub floor: Floor,
    /// For lines after a card (silent with the voice off).
    pub voice: Arc<Voice>,
    pub ui: async_channel::Sender<UiEvent>,
    /// Set when the overlay cannot show cards.
    pub notifier: Option<Arc<dyn Notifier>>,
    open: Mutex<HashMap<u64, oneshot::Sender<String>>>,
    next: AtomicU64,
}

impl Consent {
    pub fn new(
        hearing: Option<Arc<dyn Hearing>>,
        rules: Rules,
        floor: Floor,
        voice: Arc<Voice>,
        ui: async_channel::Sender<UiEvent>,
        notifier: Option<Arc<dyn Notifier>>,
    ) -> Self {
        Self {
            hearing,
            rules,
            floor,
            voice,
            ui,
            notifier,
            open: Mutex::default(),
            next: AtomicU64::new(0),
        }
    }

    /// Whether `id` is one of these cards.
    pub fn owns(id: u64) -> bool {
        (CARD_BASE..CARD_END).contains(&id)
    }

    /// Whether the questions are asked aloud.
    pub fn aloud(&self) -> bool {
        self.hearing.is_some()
    }

    /// Ask `q`: true only for a clear yes (aloud) or the first button (a
    /// card). `buttons`: the card's, `send=…` first (`skip=…` is no).
    pub async fn ask(&self, q: &Question, title: &str, buttons: [&str; 2]) -> bool {
        match &self.hearing {
            Some(h) => agree(h.as_ref(), q, &self.rules, &self.floor).await,
            None => self.card(q, title, buttons).await,
        }
    }

    /// A line after a question: through the same voice it was asked with.
    pub async fn say(&self, line: &str) {
        let _ = self.ui.send(UiEvent::Notice(line.to_string())).await;
        match &self.hearing {
            Some(h) => {
                h.say(line).await;
            }
            None => self.voice.speak(line).await,
        }
    }

    /// After a "no" on a card ("Okay, I won't."; spoken answers say it already).
    pub async fn declined(&self) {
        if self.hearing.is_none() {
            self.say(WONT_DO).await;
        }
    }

    /// A card's button, from `UiCommand::Card`.
    pub fn answer(&self, id: u64, button: &str) {
        if let Some(tx) = self.open.lock().unwrap().remove(&id) {
            let _ = tx.send(button.to_string());
        }
    }

    async fn card(&self, q: &Question, title: &str, buttons: [&str; 2]) -> bool {
        let id = CARD_BASE + self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.open.lock().unwrap().insert(id, tx);
        let buttons: Vec<String> = buttons.iter().map(|b| b.to_string()).collect();
        let _ = self
            .ui
            .send(UiEvent::HandOff {
                id,
                title: title.to_string(),
                summary: q.text.clone(),
                buttons: buttons.clone(),
            })
            .await;
        let notified = self.notifier.clone().map(|n| {
            let (title, text) = (title.to_string(), q.text.clone());
            tokio::spawn(async move { n.notify(&title, &text, &buttons).await })
        });
        let button = match notified {
            // The notification or the card, whichever is answered first.
            Some(note) => tokio::select! {
                b = rx => b.ok(),
                n = note => n.ok().flatten(),
                _ = tokio::time::sleep(CARD_WAIT) => None,
            },
            None => tokio::time::timeout(CARD_WAIT, rx)
                .await
                .ok()
                .and_then(Result::ok),
        };
        self.open.lock().unwrap().remove(&id);
        let _ = self.ui.send(UiEvent::DismissCard(id)).await;
        let yes = button.as_deref() == Some(key(SEND_BUTTON));
        tracing::info!(
            "problem report card: {}",
            if yes { "send" } else { "not sent" }
        );
        yes
    }
}

/// `send` of `send=Send`.
fn key(button: &str) -> &str {
    button.split('=').next().unwrap_or(button)
}
