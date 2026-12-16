//! Confirmers: the GTK panel bar, and a terminal prompt for `cclinux ask`.

use async_trait::async_trait;
use cc_core::Action;
use cc_core::event::WorkerId;
use cc_core::session::{Confirmer, Decision};
use cc_ui::{ConfirmId, UiEvent};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::oneshot;

/// Sends a request to the panel and waits for the button press.
pub struct UiConfirmer {
    ui: async_channel::Sender<UiEvent>,
    review_seconds: u32,
    next: AtomicU64,
    pending: Mutex<HashMap<ConfirmId, oneshot::Sender<Decision>>>,
}

impl UiConfirmer {
    pub fn new(ui: async_channel::Sender<UiEvent>, review_seconds: u32) -> Self {
        Self {
            ui,
            review_seconds: review_seconds.max(1),
            next: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
        }
    }

    /// Deliver the user's answer.
    pub fn answer(&self, id: ConfirmId, decision: Decision) {
        if let Some(tx) = self.pending.lock().unwrap().remove(&id) {
            let _ = tx.send(decision);
        }
    }

    /// Answer `Stop` to everything pending (Stop button / hotkey).
    pub fn stop_all(&self) {
        for (_, tx) in self.pending.lock().unwrap().drain() {
            let _ = tx.send(Decision::Stop);
        }
    }
}

impl UiConfirmer {
    async fn ask(&self, event: impl FnOnce(ConfirmId) -> UiEvent) -> Decision {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        if self.ui.send(event(id)).await.is_err() {
            return Decision::Stop;
        }
        rx.await.unwrap_or(Decision::Stop)
    }
}

#[async_trait]
impl Confirmer for UiConfirmer {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision {
        self.ask(|id| UiEvent::Confirm {
            id,
            worker,
            action: action.clone(),
        })
        .await
    }

    async fn review(&self, worker: WorkerId, action: &Action, reason: &str) -> Decision {
        let seconds = self.review_seconds;
        self.ask(|id| UiEvent::Review {
            id,
            worker,
            action: action.clone(),
            reason: reason.to_string(),
            seconds,
        })
        .await
    }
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
}
