//! The questions that wait for an answer, shared by the confirmer and the
//! cards it has up: a card dropped unanswered (its turn was stopped) takes its
//! question with it.

use crate::voice::Hush;
use crate::{ConfirmId, UiEvent};
use cc_core::Action;
use cc_core::action::about::About;
use cc_core::event::WorkerId;
use cc_core::session::Decision;
use cc_core::workers::is_background;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::oneshot;

/// A background card's step, the one before it and what it is for.
pub(super) type Step = (Action, Option<Action>, About);

/// A question waiting for its answer.
pub(super) struct Pending {
    pub worker: WorkerId,
    pub tx: oneshot::Sender<Decision>,
    /// A background question's speech: silenced as it is answered, by any
    /// route (`voice::hush`).
    pub hush: Option<Hush>,
    /// A background card's step (review or confirm), so a spoken answer can be
    /// checked against that step's own words and risk (and "what is it" says
    /// its content).
    pub step: Option<Step>,
}

impl Pending {
    pub fn silence(&self) {
        if let Some(h) = &self.hush {
            h.silence();
        }
    }
}

pub(super) struct Board {
    ui: async_channel::Sender<UiEvent>,
    pub pending: Mutex<HashMap<ConfirmId, Pending>>,
    /// `UiEvent::BackgroundWaiting(true)` was sent and not yet its `false`.
    /// Changed only with `pending` locked, so each is sent once.
    waiting_told: AtomicBool,
}

impl Board {
    pub fn new(ui: async_channel::Sender<UiEvent>) -> Self {
        Self {
            ui,
            pending: Mutex::new(HashMap::new()),
            waiting_told: AtomicBool::new(false),
        }
    }

    /// Put `question` up as `id`; whether it is the first background one to
    /// wait (to be told).
    pub fn add(&self, id: ConfirmId, question: Pending) -> bool {
        let background = is_background(question.worker);
        let mut pending = self.pending.lock().unwrap();
        pending.insert(id, question);
        background && !self.waiting_told.swap(true, Ordering::SeqCst)
    }

    pub fn remove(&self, id: ConfirmId) -> Option<Pending> {
        self.pending.lock().unwrap().remove(&id)
    }

    /// `question` got its answer: it falls silent and its card is gone
    /// wherever it is shown.
    pub fn settle(&self, id: ConfirmId, question: Pending, decision: Decision) {
        question.silence();
        let _ = self.ui.try_send(UiEvent::DismissCard(id));
        let _ = question.tx.send(decision);
    }

    /// Nobody waits for the answer to `id` any more; nothing when it had one.
    pub fn abandon(&self, id: ConfirmId) {
        if let Some(p) = self.remove(id) {
            self.settle(id, p, Decision::Stop);
            self.background_settled();
        }
    }

    /// After a background question went away: when none is left, say once
    /// that no background task waits any more.
    pub fn background_settled(&self) {
        let pending = self.pending.lock().unwrap();
        if !pending.values().any(|p| is_background(p.worker))
            && self.waiting_told.swap(false, Ordering::SeqCst)
        {
            let _ = self.ui.try_send(UiEvent::BackgroundWaiting(false));
        }
    }
}
