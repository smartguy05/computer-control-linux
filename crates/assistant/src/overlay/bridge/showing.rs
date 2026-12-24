//! What the overlay should show now, kept beside the mapping so all of it can
//! be told again: to an overlay that comes back and shows nothing yet, and at a
//! Stop, whatever is stale on the screen then.

use super::{Bridge, Call};
use crate::UiEvent;
use cc_core::event::WorkerId;
use cc_core::workers::is_background;
use std::collections::{BTreeMap, HashSet};

/// The foreground's turns and the cards that wait.
#[derive(Debug, Default)]
pub(super) struct Showing {
    /// Foreground turns running.
    pub running: HashSet<WorkerId>,
    /// Turns he stopped that have not ended: what they still send comes
    /// after the Stop, by another way, and is not shown.
    pub stopped: HashSet<WorkerId>,
    /// The cards that wait, by id, as they came, with the foreground turn one
    /// belongs to (`None`: background work's, a hand-off's, a reminder's). Kept
    /// to be shown again, so a review has no countdown here: whoever saw it
    /// begin may be gone, and it must not run as he comes back.
    pub cards: BTreeMap<u64, (Option<WorkerId>, UiEvent)>,
    /// The hidden apps, as last told.
    pub privacy: Option<String>,
}

impl Showing {
    /// Follow a card that goes up or is answered.
    pub fn follow(&mut self, event: &UiEvent) {
        match event {
            UiEvent::Confirm { id, worker, .. } | UiEvent::Review { id, worker, .. } => {
                let turn = (!is_background(*worker)).then_some(*worker);
                let mut kept = event.clone();
                if let UiEvent::Review { seconds, .. } = &mut kept {
                    *seconds = 0;
                }
                self.cards.insert(*id, (turn, kept));
            }
            UiEvent::HandOff { id, .. } => {
                self.cards.insert(*id, (None, event.clone()));
            }
            UiEvent::DismissCard(id) => {
                self.cards.remove(id);
            }
            UiEvent::Privacy(json) => self.privacy = Some(json.clone()),
            _ => {}
        }
    }

    /// No foreground step waits any more: its cards go.
    pub fn drop_foreground_cards(&mut self) {
        self.cards.retain(|_, (turn, _)| turn.is_none());
    }

    /// The steps that wait for an answer (reviews and confirmations), as they came.
    pub fn questions(&self) -> impl Iterator<Item = (u64, &UiEvent)> {
        self.cards.iter().filter_map(|(id, (_, event))| {
            let asks = matches!(event, UiEvent::Confirm { .. } | UiEvent::Review { .. });
            asks.then_some((*id, event))
        })
    }

    /// Whether `event` is only a stopped turn's: a card it still put up, or
    /// anything it says before its end.
    pub fn is_stopped(&self, event: &UiEvent) -> bool {
        match event {
            UiEvent::Agent(e) => self.stopped.contains(&e.worker()),
            UiEvent::Confirm { worker, .. } | UiEvent::Review { worker, .. } => {
                self.stopped.contains(worker)
            }
            _ => false,
        }
    }
}

impl Bridge {
    /// Everything the overlay should show now, for one that shows nothing yet
    /// or something stale: the drawings cleared and the foreground's cards
    /// taken down, the pill's state, the background chip (also a count of 0),
    /// the hidden-apps list, and the cards that still wait for an answer
    /// (reviews, never with a countdown, confirmations and hand-offs, until
    /// answered or dismissed).
    /// Captions are not kept: they are cleared.
    pub fn snapshot(&self) -> Vec<Call> {
        let mut calls = vec![
            Call::Clear,
            Call::Dismiss(0),
            Call::Caption("user", String::new()),
            Call::Caption("assistant", String::new()),
            // Before the state: the pill then shows the state's own words.
            Call::Caption("status", String::new()),
            Call::State(self.rest()),
            self.chip(),
        ];
        if let (true, Some(json)) = (self.privacy, &self.showing.privacy) {
            calls.push(Call::Privacy(json.clone()));
        }
        for (_, event) in self.showing.cards.values() {
            // One an overlay without cards showed as a caption is over.
            calls.extend(
                self.card(event)
                    .into_iter()
                    .filter(|c| !matches!(c, Call::Caption(..))),
            );
        }
        calls
    }

    /// A Stop took effect: the foreground rests, whatever it still sends.
    pub(super) fn stop(&mut self) -> Vec<Call> {
        self.partial.clear();
        let ended = std::mem::take(&mut self.showing.running);
        self.showing.stopped.extend(ended);
        self.showing.drop_foreground_cards();
        self.snapshot()
    }
}
