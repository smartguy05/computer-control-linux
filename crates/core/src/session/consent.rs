//! What he allowed a turn without another question, and which of its steps are
//! held for review under `confirm = "risky"`.

use super::turn::Turn;
use super::{Agent, CancelFlag};
use crate::action::Action;
use crate::action::risk::{
    Consent, Step, names_remote_access, risky_review, risky_review_after, with_consent,
};
use crate::error::Result;
use crate::event::{AgentEvent, WorkerId};
use crate::prompt::StepRecord;
use tokio::sync::mpsc::UnboundedSender;

/// The steps of the turn so far, as the risk rules take them.
fn taken(steps: &[StepRecord]) -> Vec<Step<'_>> {
    steps
        .iter()
        .map(|s| Step {
            action: &s.action,
            outcome: &s.outcome,
        })
        .collect()
}

impl Agent {
    /// [`run_turn`](Self::run_turn) for a task handed over by another turn or by
    /// the schedule: `request` may be the model's words, so what he allowed
    /// comes with it as `consent`.
    pub async fn run_task(
        &mut self,
        worker: WorkerId,
        request: &str,
        consent: Consent,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancelFlag,
    ) -> Result<String> {
        let mut turn = Turn::new(worker, request, events, cancel, true);
        turn.given = Some(consent);
        self.run_whole(turn).await
    }

    /// What he allowed in this turn: what came with the task, else what his
    /// own words so far say. Never for a task that names a remote-access tool,
    /// which the model may have learnt after he asked (SPEC §5.4).
    fn consent(&self, turn: &Turn<'_>) -> Consent {
        if names_remote_access(turn.request) {
            return Consent::default();
        }
        turn.given.unwrap_or_else(|| self.asked(turn).consent())
    }

    /// Why `action` is reviewed under `confirm = "risky"`. When somebody else may
    /// have typed too (another assistant on the same desktop, the user taking
    /// over), the turn's steps do not show what Enter submits, so only the step
    /// before counts and every Enter after typing is held.
    pub(super) fn risky(&self, turn: &Turn<'_>, action: &Action) -> Option<String> {
        let steps = taken(&turn.steps);
        let held = if turn.cancel.keyboard_was_ours() {
            risky_review_after(action, &steps)
        } else {
            risky_review(action, steps.last().map(|s| s.action))
        };
        with_consent(held, action, &steps, self.consent(turn))
    }
}
