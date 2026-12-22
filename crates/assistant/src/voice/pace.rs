//! Learning his pace (`voice.adapt_pauses`): a small running measure of the
//! pauses he went on talking after (inside a command, or after one was taken
//! as finished and he went on), and from it the trailing silence that ends a
//! recording for him: long enough for nine in ten of those pauses, never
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
    /// He went on talking after a pause of `ms`.
    pub fn heard(&mut self, ms: u32) {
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
        if self.pauses.len() < ENOUGH {
            return configured;
        }
        let mut sorted = self.pauses.clone();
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
