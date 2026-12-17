//! Confirmers: the GTK panel bar, and a terminal prompt for `cclinux ask`.

use async_trait::async_trait;
use cc_core::Action;
use cc_core::event::WorkerId;
use cc_core::session::{Confirmer, Decision};
use cc_core::workers::is_background;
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
    pending: Mutex<HashMap<ConfirmId, (WorkerId, oneshot::Sender<Decision>)>>,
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
        if let Some((_, tx)) = self.pending.lock().unwrap().remove(&id) {
            let _ = tx.send(decision);
        }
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
            .filter(|(_, (w, _))| pick(*w))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some((_, tx)) = pending.remove(&id) {
                let _ = tx.send(Decision::Stop);
            }
        }
    }
}

impl UiConfirmer {
    async fn ask(&self, worker: WorkerId, event: impl FnOnce(ConfirmId) -> UiEvent) -> Decision {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, (worker, tx));
        if self.ui.send(event(id)).await.is_err() {
            return Decision::Stop;
        }
        rx.await.unwrap_or(Decision::Stop)
    }
}

#[async_trait]
impl Confirmer for UiConfirmer {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision {
        self.ask(worker, |id| UiEvent::Confirm {
            id,
            worker,
            action: action.clone(),
        })
        .await
    }

    async fn review(&self, worker: WorkerId, action: &Action, reason: &str) -> Decision {
        // A background task's risky step waits for the user, however long it takes.
        let seconds = if is_background(worker) {
            0
        } else {
            self.review_seconds
        };
        self.ask(worker, |id| UiEvent::Review {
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

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::workers::BACKGROUND_BASE;

    async fn review(
        c: &std::sync::Arc<UiConfirmer>,
        worker: WorkerId,
    ) -> tokio::task::JoinHandle<Decision> {
        let c = c.clone();
        tokio::spawn(async move {
            c.review(worker, &Action::done("Send"), "sends a message")
                .await
        })
    }

    #[tokio::test]
    async fn background_reviews_wait_and_survive_stop() {
        let (tx, rx) = async_channel::unbounded();
        let c = std::sync::Arc::new(UiConfirmer::new(tx, 3));
        let bg = review(&c, BACKGROUND_BASE).await;
        let fg = review(&c, 0).await;
        let mut seconds = Vec::new();
        for _ in 0..2 {
            if let UiEvent::Review {
                worker, seconds: s, ..
            } = rx.recv().await.unwrap()
            {
                seconds.push((worker, s));
            }
        }
        seconds.sort();
        assert_eq!(seconds, [(0, 3), (BACKGROUND_BASE, 0)]);
        c.stop_all();
        assert_eq!(fg.await.unwrap(), Decision::Stop);
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert!(
            !bg.is_finished(),
            "Stop must not answer the background task"
        );
        c.stop_background();
        assert_eq!(bg.await.unwrap(), Decision::Stop);
    }
}
