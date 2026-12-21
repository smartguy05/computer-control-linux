//! [`SpeechRate`]: how fast replies are spoken (`voice.speech_rate`), shared by
//! the voice and every engine so "talk slower" changes the next line at once.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// The slowest and fastest rate any engine is asked for (1.0 = normal).
pub const RATE_RANGE: (f32, f32) = (0.5, 2.0);

/// A shared, adjustable speaking rate. Clones share one value. Always within
/// [`RATE_RANGE`]; a value that is not a number counts as 1.0.
#[derive(Debug, Clone)]
pub struct SpeechRate(Arc<AtomicU32>);

impl Default for SpeechRate {
    fn default() -> Self {
        Self(Arc::new(AtomicU32::new(1.0f32.to_bits())))
    }
}

impl SpeechRate {
    /// Starting at `rate`, clamped.
    pub fn new(rate: f32) -> Self {
        Self(Arc::new(AtomicU32::new(clamp(rate).to_bits())))
    }

    /// The rate now.
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::SeqCst))
    }

    /// Change the rate (clamped) and return what it became.
    pub fn set(&self, rate: f32) -> f32 {
        let rate = clamp(rate);
        self.0.store(rate.to_bits(), Ordering::SeqCst);
        rate
    }
}

/// `rate` within [`RATE_RANGE`]; anything that is not a finite number is 1.0.
pub fn clamp(rate: f32) -> f32 {
    if rate.is_finite() {
        rate.clamp(RATE_RANGE.0, RATE_RANGE.1)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_normal_speed() {
        assert_eq!(SpeechRate::default().get(), 1.0);
        assert_eq!(SpeechRate::new(1.0).get(), 1.0);
    }

    #[test]
    fn a_rate_is_kept_within_range() {
        assert_eq!(SpeechRate::new(0.9).get(), 0.9);
        assert_eq!(SpeechRate::new(0.1).get(), RATE_RANGE.0);
        assert_eq!(SpeechRate::new(9.0).get(), RATE_RANGE.1);
        assert_eq!(SpeechRate::new(f32::NAN).get(), 1.0);
        assert_eq!(SpeechRate::new(f32::INFINITY).get(), 1.0);
        let r = SpeechRate::default();
        assert_eq!(r.set(0.2), 0.5);
        assert_eq!(r.get(), 0.5);
        assert_eq!(r.set(f32::NAN), 1.0);
    }

    #[test]
    fn clones_share_one_rate() {
        let r = SpeechRate::new(1.0);
        let engine = r.clone();
        assert_eq!(r.set(0.8), 0.8);
        assert_eq!(engine.get(), 0.8, "the engine hears the change");
    }
}
