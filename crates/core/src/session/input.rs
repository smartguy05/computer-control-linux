//! Input steps: refuse typed secrets, ask for approval as the policy says, then
//! send the step to the desktop.
//!
//! The approval decision (SPEC §4, §5.4):
//! - `never`: nothing is asked.
//! - `every`: every input step goes to `Confirmer::confirm_step`.
//! - `risky`: a step goes to `Confirmer::review_step` when `risk::risky_review_after`
//!   gives a reason: everything `review_reason` flags, plus any `Risk::High` step
//!   (purchases and payments are always reviewed, whatever the model said), but
//!   not Enter after typing that provably only looks (`risk/harmless.rs`), and
//!   any step that downloads or saves a file unless his own words asked for a
//!   download (`consent.rs`, `risk/download.rs`).
//!
//! Both carry an [`Ask`]: the step before this one, the reason and the risk, so
//! a spoken question can read typed text back and ask "yes, buy it" at high
//! risk. A confirmer that only shows a card falls back to `confirm`/`review`.
//!
//! Before any of that, a `type` step holding a secret value (a card number, an
//! ID number, a key; `memory::guard::secret_value`) is refused under every
//! policy, and the model is told why, as for hidden apps. So is one that would
//! complete a card number split over the last few typing steps ("4111", Tab,
//! "1111", …). [`screen`] does this, and redacts secret values in every step's
//! `message`, `say` and tool `args`, before the step is logged or shown.
//! (`Action::validated` already redacted `say` and shape text before cutting
//! them to length, and `parse_action` its errors.)

use super::turn::Turn;
use super::{Agent, Ask, Decision};
use crate::action::risk::cause_of_review;
use crate::action::{Action, ActionKind, keys};
use crate::config::ConfirmPolicy;
use crate::error::{CoreError, Result};
use crate::event::AgentEvent;
use crate::memory::guard;
use crate::prompt::StepRecord;
use crate::traits::Desktop;
use std::time::Instant;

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

/// How many typing steps before this one may hold earlier parts of a number
/// split over several boxes ("4111", Tab, "1111", …).
const SPLIT_STEPS: usize = 6;

/// Whether typed text is only digits, whitespace and hyphens: a part of a
/// number.
fn is_number_part(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || c == '-')
}

/// The number parts typed just before this step, oldest first: the run of
/// recent `type` steps of only digits, with nothing between them but Tab.
/// Anything else (a click, other text, a refused step) ends the run.
fn parts_before(steps: &[StepRecord]) -> Vec<&str> {
    let mut parts = Vec::new();
    for step in steps.iter().rev() {
        let a = &step.action;
        let text = a.text.as_deref().unwrap_or("");
        match a.action {
            ActionKind::Type if is_number_part(text) && step.outcome == "ok" => parts.push(text),
            ActionKind::Key
                if matches!(text.trim().to_lowercase().as_str(), "tab" | "shift+tab") => {}
            // A `done` inside a turn is never a real step: it is a note recorded for
            // the model (what the user said, a repeat, the last step, a pause, a
            // rejected reply). It must not split a card number into safe parts.
            ActionKind::Done => {}
            _ => break,
        }
        if parts.len() == SPLIT_STEPS {
            break;
        }
    }
    parts.reverse();
    parts
}

/// The secret a `type` step would type, if any: in its own text, or a card
/// number it would complete after the number parts typed just before it.
fn typed_secret(action: &Action, steps: &[StepRecord]) -> Option<guard::Secret> {
    if action.action != ActionKind::Type {
        return None;
    }
    let text = action.text.as_deref().unwrap_or("");
    guard::secret_value(text).or_else(|| {
        if !is_number_part(text) {
            return None;
        }
        let mut joined = parts_before(steps).join(" ");
        joined.push(' ');
        joined.push_str(text);
        (guard::secret_value(&joined) == Some(guard::Secret::Card)).then_some(guard::Secret::Card)
    })
}

/// `action` made safe to log, show, speak and feed back to the model, and the
/// secret it would type if it is a refused `type` step. Secret values in its
/// `message` and `say` are replaced by their description ("a payment card
/// number") on every kind of step; a refused step's text becomes
/// "[a payment card number]". Runs before the step is logged or any event is
/// sent about it.
pub(super) fn screen(mut action: Action, steps: &[StepRecord]) -> (Action, Option<guard::Secret>) {
    let secret = typed_secret(&action, steps);
    if let Some(s) = secret {
        action.text = Some(format!("[{}]", s.describe()));
    }
    for field in [&mut action.message, &mut action.say] {
        if let Some(text) = field.as_mut() {
            *text = guard::redact(text);
        }
    }
    if let Some(args) = action.args.as_mut() {
        redact_strings(args);
    }
    (action, secret)
}

/// Every string in a tool's `args`, at any depth, with secret values redacted.
fn redact_strings(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(s) => *s = guard::redact(s),
        serde_json::Value::Array(items) => items.iter_mut().for_each(redact_strings),
        serde_json::Value::Object(map) => map.values_mut().for_each(redact_strings),
        _ => {}
    }
}

/// Record a `type` step refused by [`screen`], telling the model why.
fn refuse(turn: &mut Turn<'_>, action: Action, secret: guard::Secret) {
    tracing::warn!("refused to type {}", secret.describe());
    turn.record(action, secret_blocked(secret));
}

impl Agent {
    /// Apply a step that went through [`screen`]: a refused `type` step is only
    /// recorded; anything else is applied. `Some(answer)` ends the turn.
    pub(super) async fn apply_screened(
        &self,
        turn: &mut Turn<'_>,
        action: Action,
        refused: Option<guard::Secret>,
    ) -> Result<Option<String>> {
        match refused {
            Some(secret) => {
                refuse(turn, action, secret);
                Ok(None)
            }
            None => self.apply(turn, action).await,
        }
    }

    /// Run one input step (click, scroll, type, key).
    pub(super) async fn run_input(&self, turn: &mut Turn<'_>, mut action: Action) -> Result<()> {
        let worker = turn.worker;
        // `screen` ran before the step was logged; this catches any other caller.
        let (screened, secret) = screen(action, &turn.steps);
        action = screened;
        if let Some(secret) = secret {
            refuse(turn, action, secret);
            return Ok(());
        }
        let Some(desktop) = self.desktop.clone().filter(|_| self.settings.allow_actions) else {
            turn.record(
                action,
                "not allowed: desktop input is disabled; guide with point, highlight or annotate instead",
            );
            return Ok(());
        };
        let Some(asked) = self.cleared(turn, &action).await? else {
            return Ok(());
        };
        let pause = self.settings.pace.before_input();
        let pacing = Instant::now();
        // A Stop in the pause, also just after a yes or a countdown's end:
        // the step never runs.
        turn.unless_stopped(async {
            if asked {
                tokio::time::sleep(pause).await;
            } else {
                self.confirmer.before_input(worker, &action, pause).await;
            }
        })
        .await?;
        turn.waits.paced += pacing.elapsed();
        let mut outcome = execute(desktop.as_ref(), &action).await;
        // A hidden app: only the user can show it. If they do, the step runs.
        if let Err(CoreError::Hidden(app)) = &outcome {
            let shown = self.reveal(turn, &app.clone()).await;
            turn.check_stopped()?;
            if shown {
                outcome = execute(desktop.as_ref(), &action).await;
            }
        }
        match outcome {
            Ok(()) => {
                turn.emit(AgentEvent::Executed {
                    worker,
                    action: action.clone(),
                });
                let settling = Instant::now();
                tokio::time::sleep(self.settings.pace.settle(&action)).await;
                turn.waits.paced += settling.elapsed();
                turn.record(action, "ok");
            }
            Err(CoreError::Hidden(app)) => turn.record(action, super::hide::blocked(&app)),
            // The computer was locked meanwhile (or the screen is not used).
            Err(e) if let Some(reason) = e.screen_block() => {
                super::observe::unseen(turn, action, reason, &format!("{e:?}"))?;
            }
            Err(e) => turn.record(action, format!("failed: {e}")),
        }
        Ok(())
    }

    /// Ask about `action` where the policy says so: `Some(asked)` when it may
    /// run, `None` when he said no (then it is recorded as skipped).
    pub(super) async fn cleared(
        &self,
        turn: &mut Turn<'_>,
        action: &Action,
    ) -> Result<Option<bool>> {
        // Stopped since the model's reply: no card goes up any more.
        turn.check_stopped()?;
        let asking = Instant::now();
        let reason = self.asks(turn, action);
        // A card that went up just as he stopped is not waited for.
        let approval = turn.unless_stopped(self.approval(turn, action)).await?;
        if approval.is_some() {
            turn.waits.review += asking.elapsed();
        }
        match approval {
            None | Some(Decision::Run) => {}
            Some(Decision::Skip) => {
                turn.emit(AgentEvent::Skipped {
                    worker: turn.worker,
                    action: action.clone(),
                });
                turn.record(
                    action.clone(),
                    "skipped by the user; choose another step or finish",
                );
                return Ok(None);
            }
            Some(Decision::Stop) => return Err(CoreError::Cancelled),
        }
        turn.check_stopped()?;
        self.note_download(
            turn,
            action,
            reason.as_ref().map(|r| r.as_deref().unwrap_or("")),
        );
        Ok(Some(approval.is_some()))
    }

    /// Whether the policy asks about `action` now, and why (`None` inside:
    /// `confirm = "every"` needs no reason). A tool step is asked about only
    /// when it downloads a file he did not ask for (`open` on the file's link).
    fn asks(&self, turn: &Turn<'_>, action: &Action) -> Option<Option<String>> {
        match self.settings.confirm {
            ConfirmPolicy::Never => None,
            ConfirmPolicy::Every if action.action.needs_input() => Some(None),
            ConfirmPolicy::Every => self.risky(turn, action).map(|_| None),
            ConfirmPolicy::Risky => self.risky(turn, action).map(Some),
        }
    }

    /// What will happen to `action` before it runs (`AgentEvent::Planned`):
    /// the same rules as [`run_input`](Self::run_input) and the approval,
    /// after the same steps of `turn`. `refused`: [`screen`]'s verdict, or a step
    /// that needs the screen while it cannot be seen (any kind of step).
    pub(super) fn plan(
        &self,
        turn: &Turn<'_>,
        action: &Action,
        refused: bool,
    ) -> crate::event::StepPlan {
        use crate::event::StepPlan;
        if refused {
            return StepPlan::Refused;
        }
        let input = action.action.needs_input();
        if input && (self.desktop.is_none() || !self.settings.allow_actions) {
            return StepPlan::Refused;
        }
        if (input || action.action == ActionKind::Tool) && self.asks(turn, action).is_some() {
            StepPlan::Asked
        } else {
            StepPlan::Runs
        }
    }

    /// Ask the user about `action` as the confirm policy says; `None` when
    /// nothing is asked.
    async fn approval(&self, turn: &Turn<'_>, action: &Action) -> Option<Decision> {
        let previous = turn.steps.last().map(|s| &s.action);
        match self.asks(turn, action)? {
            None => {
                turn.status(&format!("Waiting for approval: {}", action.label()));
                let ask = Ask::new(turn.worker, action, previous, None);
                Some(self.confirmer.confirm_step(ask).await)
            }
            Some(reason) => {
                tracing::info!(
                    "review: a {} step is held by {}",
                    action.label(),
                    cause_of_review(&reason, action, previous)
                );
                turn.status(&format!("Review: {}", action.label()));
                let ask = Ask::new(turn.worker, action, previous, Some(&reason));
                Some(self.confirmer.review_step(ask).await)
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
        assert_eq!(typed_secret(&card, &[]), Some(guard::Secret::Card));
        for ok in [
            r#"{"action":"type","text":"07700 900123"}"#,
            r#"{"action":"type","text":"I forgot my password"}"#,
            r#"{"action":"click","x":0.1,"y":0.1,"message":"4111 1111 1111 1111"}"#,
        ] {
            assert_eq!(typed_secret(&a(ok), &[]), None, "{ok}");
        }
        let line = secret_blocked(guard::Secret::Card);
        assert!(line.starts_with("blocked:") && line.contains("card number"));
    }
}
