//! Confirmers: the panel and overlay (through `UiEvent`s), and a terminal prompt
//! for `<app> ask`.

use crate::{ConfirmId, UiEvent};
use async_trait::async_trait;
use cc_core::Action;
use cc_core::event::WorkerId;
use cc_core::session::{Confirmer, Decision};
use cc_core::workers::is_background;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::oneshot;

/// Sends a request to the panel and waits for the button press.
pub struct UiConfirmer {
    ui: async_channel::Sender<UiEvent>,
    review_seconds: u32,
    next: AtomicU64,
    pending: Mutex<HashMap<ConfirmId, (WorkerId, oneshot::Sender<Decision>)>>,
    /// Called as a background task's review card goes up (the daemon asks aloud).
    on_background_review: OnceLock<ReviewHook>,
}

/// See [`UiConfirmer::on_background_review`].
pub type ReviewHook = Arc<dyn Fn(&Action) + Send + Sync>;

/// What to ask aloud when a background step waits for approval: the model's own
/// question (`say`), or one built from the step's description.
pub fn review_question(action: &Action) -> String {
    if let Some(q) = &action.say {
        return q.clone();
    }
    match action.message.as_deref().map(str::trim) {
        Some(m) if !m.is_empty() => {
            let m = m.trim_end_matches('.');
            format!("Your background task is ready to go on: {m}. Should I go ahead?")
        }
        _ => "Your background task needs your OK for its next step. Should I go ahead?".into(),
    }
}

impl UiConfirmer {
    pub fn new(ui: async_channel::Sender<UiEvent>, review_seconds: u32) -> Self {
        Self {
            ui,
            review_seconds: review_seconds.max(1),
            next: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
            on_background_review: OnceLock::new(),
        }
    }

    /// Run `hook` whenever a background task's step waits for approval.
    pub fn on_background_review(&self, hook: ReviewHook) {
        let _ = self.on_background_review.set(hook);
    }

    /// The background review waiting for an answer, if exactly one is (so a spoken
    /// "yes" can only mean that one).
    pub fn only_background_review(&self) -> Option<ConfirmId> {
        let pending = self.pending.lock().unwrap();
        let mut ids = pending
            .iter()
            .filter(|(_, (w, _))| is_background(*w))
            .map(|(id, _)| *id);
        match (ids.next(), ids.next()) {
            (Some(id), None) => Some(id),
            _ => None,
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
            if let Some(hook) = self.on_background_review.get() {
                hook(action);
            }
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

    /// A card with "Allow once" and "Keep hidden". Its buttons come back like a
    /// background approval card's (`approve` / `skip`); Stop keeps the app hidden.
    async fn reveal(&self, worker: WorkerId, app: &str) -> bool {
        let mut card = 0;
        let decision = self
            .ask(worker, |id| {
                card = id;
                let (title, summary) = reveal_card(app);
                UiEvent::HandOff {
                    id,
                    title,
                    summary,
                    buttons: REVEAL_BUTTONS.iter().map(|b| b.to_string()).collect(),
                }
            })
            .await;
        // Answered some other way (Stop): take the card down.
        let _ = self.ui.send(UiEvent::DismissCard(card)).await;
        decision == Decision::Run
    }
}

/// Buttons on the "show this hidden app?" card.
pub const REVEAL_BUTTONS: [&str; 2] = ["approve=Allow once", "skip=Keep hidden"];

/// Title and text of the "show this hidden app?" card.
pub fn reveal_card(app: &str) -> (String, String) {
    (
        format!("{app} is hidden"),
        format!("The assistant needs {app} for this request. Show it until the request is done?"),
    )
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

    async fn reveal(&self, _: WorkerId, app: &str) -> bool {
        let app = app.to_string();
        tokio::task::spawn_blocking(move || {
            use std::io::Write;
            eprint!("{app} is hidden. Show it to the assistant for this request?  [y/N] ");
            let _ = std::io::stderr().flush();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).is_ok()
                && matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
        })
        .await
        .unwrap_or(false)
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

    #[tokio::test]
    async fn a_hidden_app_is_shown_only_on_allow_once() {
        for (answer, shown) in [
            (Decision::Run, true),
            (Decision::Skip, false),
            (Decision::Stop, false),
        ] {
            let (tx, rx) = async_channel::unbounded();
            let c = Arc::new(UiConfirmer::new(tx, 3));
            let asking = {
                let c = c.clone();
                tokio::spawn(async move { c.reveal(0, "Signal").await })
            };
            let UiEvent::HandOff {
                id, title, buttons, ..
            } = rx.recv().await.unwrap()
            else {
                panic!("expected a card");
            };
            assert_eq!(title, "Signal is hidden");
            assert_eq!(buttons, REVEAL_BUTTONS);
            c.answer(id, answer);
            assert_eq!(asking.await.unwrap(), shown, "{answer:?}");
            assert!(matches!(rx.recv().await.unwrap(), UiEvent::DismissCard(i) if i == id));
        }
    }

    #[tokio::test]
    async fn background_reviews_are_announced_and_answerable_by_id() {
        let (tx, rx) = async_channel::unbounded();
        let c = Arc::new(UiConfirmer::new(tx, 3));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        c.on_background_review(Arc::new(move |a: &Action| {
            log.lock().unwrap().push(review_question(a));
        }));
        let fg = review(&c, 0).await;
        let _ = rx.recv().await;
        // A foreground review is neither announced nor answerable by voice.
        assert!(asked.lock().unwrap().is_empty());
        assert_eq!(c.only_background_review(), None);
        let bg = review(&c, BACKGROUND_BASE).await;
        let _ = rx.recv().await;
        assert_eq!(asked.lock().unwrap().len(), 1);
        let id = c.only_background_review().expect("one background review");
        c.answer(id, Decision::Run);
        assert_eq!(bg.await.unwrap(), Decision::Run);
        assert_eq!(c.only_background_review(), None);
        c.stop_all();
        let _ = fg.await;
    }

    #[tokio::test]
    async fn with_two_background_reviews_waiting_neither_is_the_only_one() {
        use cc_core::workers::SCHEDULED_BASE;
        let (tx, rx) = async_channel::unbounded();
        let c = Arc::new(UiConfirmer::new(tx, 3));
        let first = review(&c, BACKGROUND_BASE).await;
        let first_id = match rx.recv().await.unwrap() {
            UiEvent::Review { id, .. } => id,
            _ => unreachable!(),
        };
        let second = review(&c, SCHEDULED_BASE).await;
        let second_id = match rx.recv().await.unwrap() {
            UiEvent::Review { id, .. } => id,
            _ => unreachable!(),
        };
        assert_eq!(
            c.only_background_review(),
            None,
            "a \"yes\" could mean either"
        );
        c.answer(first_id, Decision::Skip);
        assert_eq!(first.await.unwrap(), Decision::Skip);
        assert_eq!(c.only_background_review(), Some(second_id));
        c.stop_background();
        assert_eq!(second.await.unwrap(), Decision::Stop);
    }

    #[test]
    fn questions_prefer_the_models_words() {
        let mut a = Action::done("Click Submit.");
        assert_eq!(
            review_question(&a),
            "Your background task is ready to go on: Click Submit. Should I go ahead?"
        );
        a.say = Some("The form is filled in. Want me to send it?".into());
        assert_eq!(
            review_question(&a),
            "The form is filled in. Want me to send it?"
        );
        assert!(review_question(&Action::default()).contains("Should I go ahead?"));
    }

    #[test]
    fn background_questions_come_from_the_shared_builder() {
        let mut a = Action::done("Click Submit.");
        assert_eq!(
            review_question(&a),
            cc_core::session::question::background_question(&a)
        );
        a.say = Some("Want me to send it?".into());
        assert_eq!(
            review_question(&a),
            cc_core::session::question::background_question(&a)
        );
    }
}
