//! Requests the session answers itself before they reach an agent: nothing at
//! all while a spoken approval is open (its answer must not also be a request),
//! "snooze" or "done" to the reminder just heard, an answer to the one
//! background step waiting for approval (`approve::background_reply`: the same
//! rules as a spoken question, so a high-risk step needs "yes, pay it"), "show
//! me" and "stop the background task".

use crate::UiCommand;
use crate::approve::{Reply, background_reply};
use crate::background::{Hub, Intercepted};
use crate::confirm::UiConfirmer;
use crate::schedule::Reminders;
use crate::voice::Voice;
use std::sync::Arc;
use tokio::sync::mpsc;

/// Shown when something is submitted while a spoken question waits for its answer.
const WAITING_FOR_ANSWER: &str =
    "I'm waiting for your answer to my question first. Say yes or no, or press Stop.";

/// The coordinator's interceptor: true when `text` was answered here (as a
/// command sent on `cmds`) and must not start a turn.
pub(super) fn interceptor(
    hub: Option<&Arc<Hub>>,
    reminders: Option<&Arc<Reminders>>,
    cmds: mpsc::UnboundedSender<UiCommand>,
    confirm: Arc<UiConfirmer>,
    voice: Arc<Voice>,
) -> Arc<dyn Fn(&str) -> bool + Send + Sync> {
    let weak = hub.map(Arc::downgrade);
    let floor = voice.floor();
    // Weak, like the reminders: nothing here should keep the voice alive.
    let voice = Arc::downgrade(&voice);
    // Weak: the reminders hold the coordinator, which holds this.
    let reminders = reminders.map(Arc::downgrade);
    Arc::new(move |text: &str| {
        // A spoken question has the floor: whatever arrives now (the hands-free
        // loop, the panel) is held back, never a new request.
        if floor.is_open() {
            tracing::info!("held back a request while a spoken approval is open");
            if let Some(voice) = voice.upgrade() {
                voice.notice(WAITING_FOR_ANSWER);
            }
            return true;
        }
        // "Snooze" / "done" answers the reminder just heard.
        if let Some(r) = reminders.as_ref().and_then(|r| r.upgrade())
            && r.intercept(text)
        {
            return true;
        }
        let Some(hub) = weak.as_ref().and_then(|w| w.upgrade()) else {
            return false;
        };
        // An answer to the background step that asked aloud.
        if let Some((id, action, previous)) = confirm.only_background_step() {
            match background_reply(text, &action, previous.as_ref()) {
                Reply::Answer(decision) => {
                    let _ = cmds.send(UiCommand::Confirm { id, decision });
                    return true;
                }
                Reply::AskAgain(line) => {
                    if let Some(voice) = voice.upgrade() {
                        voice.notice(line.clone());
                        tokio::spawn(async move { voice.speak(&line).await });
                    }
                    return true;
                }
                Reply::NotAnAnswer => {}
            }
        }
        match hub.intercept(text) {
            Intercepted::ShowMe(id) => {
                let _ = cmds.send(UiCommand::Card {
                    id,
                    button: "show".into(),
                });
                true
            }
            Intercepted::StopBackground => {
                let _ = cmds.send(UiCommand::StopBackground);
                true
            }
            Intercepted::No => false,
        }
    })
}
