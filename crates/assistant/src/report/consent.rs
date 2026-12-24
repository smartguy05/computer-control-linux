//! How a report's questions are put to the user, and their yes read:
//!
//! - With a voice (the session's own, or `Parts::hearing` in tests), aloud
//!   through `approve::converse` ([`agree`]), whatever `control.approve_by`
//!   says: this is consent to send data off the machine. The question is also
//!   shown (`UiEvent::Notice`). The approval floor is marked as asking for the
//!   whole exchange, so nothing said meanwhile becomes a request, and the
//!   floor's turn ([`Consent::hold`]) is held so no approval asks at the same
//!   time (one "yes" must never answer two questions). If the question cannot
//!   be played or the answer heard, the card asks instead.
//! - With the voice off, a card (`UiEvent::HandOff` with `SEND_BUTTON` /
//!   `SKIP_BUTTON`, answered by `UiCommand::Card`), and a notification when
//!   the overlay cannot show cards. Dismissed, timed out or anything but
//!   "send": no.
//! - The Stop key (`Floor::stop`, from `Voice::stop`) ends a question at once,
//!   spoken or on a card: [`Said::Stopped`], nothing sent, nothing more said.
//!
//! The only inputs are the user's microphone after the question and the
//! card's buttons; nothing the model writes reaches here.

use super::ask::SEND_BUTTON;
use crate::approve::{Floor, Hearing, Question, Rules, Spoken, UNHEARD_NOTICE, converse_with};
use crate::voice::Voice;
use crate::{Notifier, UiEvent};
use cc_core::session::Decision;
use cc_core::session::question::WONT_DO;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{OwnedMutexGuard, oneshot};

/// The picture card's buttons.
pub const PICTURE_BUTTONS: [&str; 2] = ["send=Include it", "skip=Text only"];

/// Report cards' ids: below the hand-offs' (`1 << 40`), far above approvals'.
pub const CARD_BASE: u64 = 1 << 39;
const CARD_END: u64 = 1 << 40;

/// A card ended by the Stop key.
const STOPPED: &str = "stop";

/// How long a card waits for its answer before it counts as no.
const CARD_WAIT: Duration = Duration::from_secs(5 * 60);

/// How a question was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Said {
    /// A clear yes, or the card's first button.
    Yes,
    /// Anything else: no, unclear, silence, a timeout, dismissed.
    No,
    /// The Stop key, or a spoken "stop": end the whole report.
    Stopped,
}

/// The Stop key was pressed while waiting.
pub(crate) struct Stopped;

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

    /// Wait for the floor's turn to ask aloud (an approval being asked goes
    /// first); held until the guard is dropped. `Ok(None)` without a voice.
    pub async fn hold(&self) -> Result<Option<OwnedMutexGuard<()>>, Stopped> {
        if !self.aloud() {
            return Ok(None);
        }
        let mut stops = self.floor.stops();
        tokio::select! {
            biased;
            () = stops.stopped() => Err(Stopped),
            turn = self.floor.turn() => Ok(Some(turn)),
        }
    }

    /// Ask `q`: [`Said::Yes`] only for a clear yes (aloud) or the first button
    /// (a card). `buttons`: the card's, `send=…` first (`skip=…` is no).
    /// `declined`: said after a spoken no.
    pub async fn ask(&self, q: &Question, title: &str, buttons: [&str; 2], declined: &str) -> Said {
        let Some(h) = &self.hearing else {
            return self.card(q, title, buttons).await;
        };
        let _ = self.ui.send(UiEvent::Notice(q.text.clone())).await;
        let mut stops = self.floor.stops();
        let spoken = tokio::select! {
            biased;
            () = stops.stopped() => None,
            s = converse_with(h.as_ref(), q, &self.rules, &self.floor, declined) => Some(s),
        };
        match spoken {
            None => {
                tracing::info!("problem report: ended by the Stop key");
                Said::Stopped
            }
            Some(Spoken::Answered(Decision::Run)) => Said::Yes,
            Some(Spoken::Answered(Decision::Stop)) => Said::Stopped,
            Some(Spoken::Answered(_)) => Said::No,
            Some(Spoken::Unheard) => {
                // No speaker or microphone: the card asks instead.
                let _ = self.ui.send(UiEvent::Notice(UNHEARD_NOTICE.into())).await;
                self.card(q, title, buttons).await
            }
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

    async fn card(&self, q: &Question, title: &str, buttons: [&str; 2]) -> Said {
        let mut stops = self.floor.stops();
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
        let notified = self.notifier.clone().filter(|n| n.wanted()).map(|n| {
            let (title, text) = (title.to_string(), q.text.clone());
            tokio::spawn(async move { n.notify(&title, &text, &buttons).await })
        });
        let note = async move {
            match notified {
                Some(note) => note.await.ok().flatten(),
                None => std::future::pending().await,
            }
        };
        // The card, the notification or the Stop key, whichever comes first.
        let button = tokio::select! {
            () = stops.stopped() => Some(STOPPED.to_string()),
            b = rx => b.ok(),
            n = note => n,
            _ = tokio::time::sleep(CARD_WAIT) => None,
        };
        self.open.lock().unwrap().remove(&id);
        let _ = self.ui.send(UiEvent::DismissCard(id)).await;
        let said = match button.as_deref() {
            Some(b) if b == key(SEND_BUTTON) => Said::Yes,
            Some(STOPPED) => Said::Stopped,
            _ => Said::No,
        };
        tracing::info!("problem report card: {said:?}");
        said
    }
}

/// `send` of `send=Send`.
fn key(button: &str) -> &str {
    button.split('=').next().unwrap_or(button)
}
