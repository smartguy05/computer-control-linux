//! What he allowed a turn without another question, and which of its steps are
//! held for review under `confirm = "risky"`.

use super::turn::Turn;
use super::{Agent, CancelFlag, Carried, LiveWords};
use crate::action::Action;
use crate::action::about::fetched;
use crate::action::risk::{
    Consent, DOWNLOAD_REASON, SAVE_REASON, Step, fetches_remote_access, names_remote_access,
    risky_review, risky_review_after, with_consent,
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

/// The downloads he said yes to when a step asked. One download may take
/// several steps ("Click Download", then "Click Save"): his yes covers them all,
/// but no other file, where the steps name it.
#[derive(Debug, Clone, Default)]
pub(super) struct Approved {
    any: bool,
    /// One of them had no name yet: the next name is its.
    unnamed: bool,
    names: Vec<String>,
}

impl Approved {
    /// He said yes to `action`, which fetches `file`.
    fn add(&mut self, file: Option<String>) {
        self.any = true;
        match file {
            Some(name) => self.names.push(name.to_lowercase()),
            None => self.unnamed = true,
        }
    }

    fn covers(&self, file: Option<&str>) -> bool {
        self.any && file.is_none_or(|f| self.unnamed || self.names.contains(&f.to_lowercase()))
    }

    /// A step it covers ran: the unnamed one is this file from now on.
    fn took(&mut self, file: Option<String>) {
        if let Some(name) = file.map(|f| f.to_lowercase())
            && !self.names.contains(&name)
        {
            self.unnamed = false;
            self.names.push(name);
        }
    }
}

/// `said` is empty when he did not ask for the move (the back desk failed).
fn moved_request(task: &str, said: &str) -> String {
    if said.trim().is_empty() {
        return task.to_string();
    }
    format!("{task}\nThe user then said: \"{}\"", said.trim())
}

impl Agent {
    /// Run a single action of a live conversation, `words` being what he said
    /// in it.
    pub async fn perform_live(
        &self,
        worker: WorkerId,
        action: Action,
        words: &mut LiveWords,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancelFlag,
    ) -> Result<String> {
        let asked = words.asked();
        words.lets_in |= asked.names_remote_access() || crate::action::risk::names_one(&action);
        let mut turn = Turn::new(worker, "", events, cancel, false);
        turn.given = Some(asked.consent());
        turn.lets_in = words.lets_in;
        turn.approved = words.approved.clone();
        let out = self.perform_in(&mut turn, action).await;
        words.approved = turn.approved;
        out
    }

    /// `action`, marked when it gets a tool that lets someone else use the
    /// computer by his request or a step before it, whatever it says itself
    /// ([`Action::lets_in`]).
    pub(super) fn lets_in(&self, turn: &Turn<'_>, mut action: Action) -> Action {
        let previous = turn.steps.last().map(|s| &s.action);
        action.lets_in = fetches_remote_access(&action, &taken(&turn.steps))
            || crate::action::risk::downloads(&action, previous)
                && (turn.lets_in
                    || names_remote_access(turn.request)
                    || self.asked(turn).names_remote_access());
        action
    }

    /// Note what became of a step that may fetch a file: `reason` is what it was
    /// asked about, if it was, and he let it run.
    pub(super) fn note_download(&self, turn: &mut Turn<'_>, action: &Action, reason: Option<&str>) {
        let previous = turn.steps.last().map(|s| &s.action);
        if !crate::action::risk::downloads(action, previous) {
            return;
        }
        let file = fetched::file(action, previous);
        match reason {
            Some(DOWNLOAD_REASON | SAVE_REASON) => turn.approved.add(file),
            Some(_) => {}
            None if turn.approved.covers(file.as_deref()) => turn.approved.took(file),
            None => {}
        }
    }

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

    /// [`run_turn`](Self::run_turn) for a task he brought from the background to
    /// his screen with `said`: `request` with what he allowed it, then those words.
    pub(crate) async fn run_moved(
        &mut self,
        worker: WorkerId,
        task: Carried,
        said: String,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancelFlag,
    ) -> Result<String> {
        let request = moved_request(&task.text, &said);
        let mut turn = Turn::new(worker, &request, events, cancel, true);
        turn.moved = Some((task, said));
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
        let mut consent = self.consent(turn);
        if !consent.download {
            let file = fetched::file(action, steps.last().map(|s| s.action));
            // Never a program's file: that is asked at high risk.
            consent.download = turn.approved.covers(file.as_deref());
        }
        with_consent(held, action, &steps, consent)
    }
}
