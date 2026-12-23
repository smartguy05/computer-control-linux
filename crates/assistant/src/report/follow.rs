//! What the reporter keeps from the agent events: the recent foreground turns
//! (for the report), which foreground turns are running now (no offer while
//! one runs: its approvals may ask at any moment), and the signal a finished
//! turn gives the trouble detector.

use super::reporter::RECENT;
use crate::memory::TurnLog;
use crate::session::retry::RETRY_NOTE;
use cc_core::AgentEvent;
use cc_core::event::WorkerId;
use cc_core::report::{Detector, Ended, RetryEnd, Signal, Trouble, TurnFacts};
use cc_core::workers::is_background;
use std::collections::{HashMap, HashSet, VecDeque};

/// The reporter's state, behind its lock.
pub(super) struct State {
    pub detector: Detector,
    log: TurnLog,
    errors: HashMap<WorkerId, String>,
    pub recent: VecDeque<TurnFacts>,
    /// Foreground turns started and not finished.
    running: HashSet<WorkerId>,
    /// A request was just passed on to run: its turn has not said `Started`
    /// yet, so an offer in this gap would be asked over it.
    expected: Option<std::time::Instant>,
}

/// How long a passed-on request counts as a turn about to start. Something
/// else may take it (a reminder answer, a retry offer), so it is not for ever.
const EXPECT: std::time::Duration = std::time::Duration::from_secs(5);

impl State {
    pub fn new(detector: Detector) -> Self {
        Self {
            detector,
            log: TurnLog::default(),
            errors: HashMap::new(),
            recent: VecDeque::new(),
            running: HashSet::new(),
            expected: None,
        }
    }

    /// Whether a foreground turn is running.
    pub fn turn_running(&self) -> bool {
        !self.running.is_empty() || self.expected.is_some_and(|t| t.elapsed() < EXPECT)
    }

    /// A request was passed on to run as a turn.
    pub fn expect_turn(&mut self) {
        self.expected = Some(std::time::Instant::now());
    }

    /// Follow `e`; the detector's signal when it finished a turn. A
    /// background task that ended in an error counts as a failed hand-off
    /// (the user was told it failed); a retried request's turn is the
    /// retry's end.
    pub fn follow(&mut self, e: &AgentEvent) -> Option<Signal> {
        match e {
            AgentEvent::Started { worker, .. } if !is_background(*worker) => {
                self.expected = None;
                self.running.insert(*worker);
            }
            AgentEvent::Finished { worker } => {
                self.running.remove(worker);
            }
            AgentEvent::Error { worker, message } => {
                self.errors.insert(*worker, message.clone());
            }
            _ => {}
        }
        let turn = self.log.on_event(e)?;
        let error = self.errors.remove(&e.worker());
        let ended = match &error {
            Some(msg) => Trouble::of(msg).map_or(Ended::Cancelled, Ended::Failed),
            None => Ended::Ok,
        };
        let retried = turn.request.contains(RETRY_NOTE);
        let request = turn
            .request
            .split(RETRY_NOTE)
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        // The model's words never reach a report as his.
        let request = if turn.model_worded {
            String::new()
        } else {
            request
        };
        if turn.foreground && !turn.model_worded && ended != Ended::Cancelled {
            self.recent.push_back(TurnFacts {
                said: request.clone(),
                ok: ended == Ended::Ok,
                failure: error.map(|m| format!("(Couldn't finish: {m}.)")),
                steps: turn.steps.clone(),
            });
            while self.recent.len() > RECENT {
                self.recent.pop_front();
            }
        }
        let background = !turn.foreground || is_background(e.worker());
        Some(match (retried, ended) {
            (true, Ended::Ok) => Signal::Retry(RetryEnd::Succeeded),
            (true, Ended::Failed(_)) => Signal::Retry(RetryEnd::Failed),
            (_, Ended::Failed(_)) if background => Signal::HandOffFailed { request },
            _ => Signal::Turn {
                request,
                ended,
                foreground: turn.foreground,
            },
        })
    }
}
