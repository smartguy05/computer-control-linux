//! Requests the session answers itself before they reach an agent: "snooze" or
//! "done" to the reminder just heard, "yes" / "no" to the one background step
//! waiting for approval, "show me" and "stop the background task".

use crate::UiCommand;
use crate::background::{Hub, Intercepted};
use crate::confirm::UiConfirmer;
use crate::schedule::Reminders;
use cc_core::session::Decision;
use std::sync::Arc;
use tokio::sync::mpsc;

/// The coordinator's interceptor: true when `text` was answered here (as a
/// command sent on `cmds`) and must not start a turn.
pub(super) fn interceptor(
    hub: Option<&Arc<Hub>>,
    reminders: Option<&Arc<Reminders>>,
    cmds: mpsc::UnboundedSender<UiCommand>,
    confirm: Arc<UiConfirmer>,
) -> Arc<dyn Fn(&str) -> bool + Send + Sync> {
    let weak = hub.map(Arc::downgrade);
    // Weak: the reminders hold the coordinator, which holds this.
    let reminders = reminders.map(Arc::downgrade);
    Arc::new(move |text: &str| {
        // "Snooze" / "done" answers the reminder just heard.
        if let Some(r) = reminders.as_ref().and_then(|r| r.upgrade())
            && r.intercept(text)
        {
            return true;
        }
        let Some(hub) = weak.as_ref().and_then(|w| w.upgrade()) else {
            return false;
        };
        // "Yes" / "no" answers the background step that asked aloud.
        if let Some(yes) = crate::background::approval(text)
            && let Some(id) = confirm.only_background_review()
        {
            let decision = if yes { Decision::Run } else { Decision::Skip };
            let _ = cmds.send(UiCommand::Confirm { id, decision });
            return true;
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
