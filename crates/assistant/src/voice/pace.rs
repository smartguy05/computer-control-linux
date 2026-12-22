//! Learning his pace (`voice.adapt_pauses`): a small running measure of the
//! pauses he went on talking after (inside a command, where the short
//! silence governs, or after one was taken as finished and he went on, up to
//! [`LONGEST`]), and from it the trailing silence that ends a recording for
//! him: long enough for nine in ten of those pauses, never
//! below the configured `voice.silence_ms` and never above [`LONGEST`].
//!
//! Numbers only (milliseconds): no audio, no words. Kept with the app's
//! other state (`pace.json` in the data folder) by the session, never by a
//! test.

use serde::{Deserialize, Serialize};

/// The longest trailing silence it ever asks for (unless the config's own
/// `silence_ms` is longer).
pub const LONGEST: u32 = 2000;

/// Pauses remembered, the newest kept: his pace may change.
pub const KEPT: usize = 40;

/// Pauses needed before the measure is used.
pub const ENOUGH: usize = 5;

/// Added to the measure: a pause as long as his usual one must not just end it.
pub const MARGIN_MS: u32 = 150;

/// The pauses he went on after, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pace {
    pauses: Vec<u32>,
}

impl Pace {
    /// He went on talking after a pause of `ms`. One longer than [`LONGEST`]
    /// is not learnt: no trailing silence it may ask for would have bridged
    /// it (a thinking pause, for the graded wait and the carry-on), and a few
    /// of them would make every command wait the longest.
    pub fn heard(&mut self, ms: u32) {
        if ms > LONGEST {
            return;
        }
        self.pauses.push(ms);
        if self.pauses.len() > KEPT {
            let extra = self.pauses.len() - KEPT;
            self.pauses.drain(..extra);
        }
    }

    /// Pauses remembered.
    pub fn len(&self) -> usize {
        self.pauses.len()
    }

    /// Whether none are remembered.
    pub fn is_empty(&self) -> bool {
        self.pauses.is_empty()
    }

    /// The trailing silence that ends a recording for him, given the
    /// configured one: `configured` until [`ENOUGH`] pauses are known, then
    /// the pause nine in ten of his fit in plus [`MARGIN_MS`], within
    /// `configured..=max(configured, LONGEST)`.
    pub fn silence_ms(&self, configured: u32) -> u32 {
        let highest = configured.max(LONGEST);
        // As `heard` keeps them (a file may be older).
        let mut sorted: Vec<u32> = self
            .pauses
            .iter()
            .copied()
            .filter(|&p| p <= LONGEST)
            .collect();
        if sorted.len() < ENOUGH {
            return configured;
        }
        sorted.sort_unstable();
        // The pause nine in ten fit into (nearest rank).
        let rank = (sorted.len() * 9).div_ceil(10).max(1) - 1;
        let usual = sorted[rank].saturating_add(MARGIN_MS);
        usual.clamp(configured, highest)
    }
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
