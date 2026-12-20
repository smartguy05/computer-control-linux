//! Input steps: refuse typed secrets, ask for approval as the policy says, then
//! send the step to the desktop.
//!
//! The approval decision (SPEC §4, §5.4):
//! - `never`: nothing is asked.
//! - `every`: every input step goes to `Confirmer::confirm`.
//! - `risky`: a step goes to `Confirmer::review` when `risk::risky_review` gives
//!   a reason: everything `review_reason` flags, plus any `Risk::High` step
//!   (purchases and payments are always reviewed, whatever the model said).
//!
//! Before any of that, a `type` step holding a secret value (a card number, an
//! ID number, a key; `memory::guard::secret_value`) is refused under every
//! policy, and the model is told why, as for hidden apps.

use super::turn::Turn;
use super::{Agent, Decision};
use crate::action::{Action, ActionKind, keys};
use crate::config::ConfirmPolicy;
use crate::error::{CoreError, Result};
use crate::event::AgentEvent;
use crate::memory::guard;
use crate::traits::Desktop;

/// The outcome the model gets for a refused secret, e.g. "blocked: that text
/// looks like a payment card number …".
pub(super) fn secret_blocked(secret: guard::Secret) -> String {
    format!(
        "blocked: that text looks like {}. Never type card numbers, bank details, ID numbers, \
         keys or one-time codes. Tell the user this needs them to type it themselves, or to ask \
         a helper.",
        secret.describe()
    )
}

/// The secret a `type` step would type, if any.
fn typed_secret(action: &Action) -> Option<guard::Secret> {
    (action.action == ActionKind::Type)
        .then(|| guard::secret_value(action.text.as_deref().unwrap_or("")))
        .flatten()
}

impl Agent {
    /// Run one input step (click, scroll, type, key).
    pub(super) async fn run_input(&self, turn: &mut Turn<'_>, mut action: Action) -> Result<()> {
        let worker = turn.worker;
        if let Some(secret) = typed_secret(&action) {
            tracing::warn!("refused to type {}", secret.describe());
            // The secret is not kept in the step history sent back to the model.
            action.text = Some(format!("[{}]", secret.describe()));
            turn.record(action, secret_blocked(secret));
            return Ok(());
        }
        let Some(desktop) = self.desktop.clone().filter(|_| self.settings.allow_actions) else {
            turn.record(
                action,
                "not allowed: desktop input is disabled; guide with point, highlight or annotate instead",
            );
            return Ok(());
        };
        if let Some(decision) = self.approval(turn, &action).await {
            match decision {
                Decision::Run => {}
                Decision::Skip => {
                    turn.emit(AgentEvent::Skipped {
                        worker,
                        action: action.clone(),
                    });
                    turn.record(action, "skipped by the user; choose another step or finish");
                    return Ok(());
                }
                Decision::Stop => return Err(CoreError::Cancelled),
            }
        }
        if turn.cancel.is_cancelled() {
            return Err(CoreError::Cancelled);
        }
        tokio::time::sleep(self.settings.pace.before_input()).await;
        let mut outcome = execute(desktop.as_ref(), &action).await;
        // A hidden app: only the user can show it. If they do, the step runs.
        if let Err(CoreError::Hidden(app)) = &outcome
            && self.reveal(turn, &app.clone()).await
        {
            outcome = execute(desktop.as_ref(), &action).await;
        }
        match outcome {
            Ok(()) => {
                turn.emit(AgentEvent::Executed {
                    worker,
                    action: action.clone(),
                });
                tokio::time::sleep(self.settings.pace.settle(&action)).await;
                turn.record(action, "ok");
            }
            Err(CoreError::Hidden(app)) => turn.record(action, super::hide::blocked(&app)),
            Err(e) => turn.record(action, format!("failed: {e}")),
        }
        Ok(())
    }

    /// Ask the user about `action` as the confirm policy says; `None` when
    /// nothing is asked.
    async fn approval(&self, turn: &Turn<'_>, action: &Action) -> Option<Decision> {
        let previous = turn.steps.last().map(|s| &s.action);
        match self.settings.confirm {
            ConfirmPolicy::Never => None,
            ConfirmPolicy::Every => {
                turn.status(&format!("Waiting for approval: {}", action.label()));
                Some(self.confirmer.confirm(turn.worker, action).await)
            }
            ConfirmPolicy::Risky => {
                let reason = crate::action::risk::risky_review(action, previous)?;
                turn.status(&format!("Review: {}", action.label()));
                Some(self.confirmer.review(turn.worker, action, &reason).await)
            }
        }
    }
}

/// Send one validated input action to the desktop.
pub async fn execute(desktop: &dyn Desktop, action: &Action) -> Result<()> {
    let at = || {
        action
            .point()
            .ok_or_else(|| CoreError::InvalidAction("missing x/y".into()))
    };
    match action.action {
        ActionKind::Click => {
            desktop
                .click(
                    at()?,
                    action.button.unwrap_or_default(),
                    action.double == Some(true),
                )
                .await
        }
        ActionKind::Scroll => desktop.scroll(at()?, action.pixels.unwrap_or(0)).await,
        ActionKind::Type => {
            desktop
                .type_text(action.text.as_deref().unwrap_or(""))
                .await
        }
        ActionKind::Key => {
            let chord = keys::parse_chord(action.text.as_deref().unwrap_or(""))
                .map_err(CoreError::InvalidAction)?;
            desktop.key(&chord).await
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_typed_secret_values_are_refused() {
        let a = |json: &str| serde_json::from_str::<Action>(json).unwrap();
        let card = a(r#"{"action":"type","text":"4111 1111 1111 1111"}"#);
        assert_eq!(typed_secret(&card), Some(guard::Secret::Card));
        for ok in [
            r#"{"action":"type","text":"07700 900123"}"#,
            r#"{"action":"type","text":"I forgot my password"}"#,
            r#"{"action":"click","x":0.1,"y":0.1,"message":"4111 1111 1111 1111"}"#,
        ] {
            assert_eq!(typed_secret(&a(ok)), None, "{ok}");
        }
        let line = secret_blocked(guard::Secret::Card);
        assert!(line.starts_with("blocked:") && line.contains("card number"));
    }
}
