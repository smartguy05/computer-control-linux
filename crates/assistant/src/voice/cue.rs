//! When to play the "I'm listening" tock after the wake word.
//!
//! Said in one breath ("Juniper, open a new tab"), a sound mid-sentence only throws
//! the user off: the pill turning blue is enough. Only a pause after the name gets
//! the soft tock, so they know to go on. Decided on audio time, not the clock: the
//! audio queued while whisper checked the wake word already shows whether they
//! kept talking.

use cc_audio::VadEvent;

/// The end of the wake phrase itself, which may still be in the first frames.
const WAKE_TAIL_MS: u32 = 150;
/// Quiet after the name, past the tail, that counts as a pause.
const PAUSE_MS: u32 = 600;

/// Fed every frame recorded after the wake word.
#[derive(Debug)]
pub struct PauseCue {
    sample_rate: u32,
    heard_ms: u32,
    done: bool,
}

impl PauseCue {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(1),
            heard_ms: 0,
            done: false,
        }
    }

    /// `true` exactly once: when the user has paused long enough to need the cue.
    pub fn push(&mut self, frame: &[i16], event: VadEvent) -> bool {
        if self.done {
            return false;
        }
        self.heard_ms += (frame.len() as u64 * 1000 / u64::from(self.sample_rate)) as u32;
        if event == VadEvent::SpeechStart && self.heard_ms > WAKE_TAIL_MS {
            // They kept talking: no sound at all.
            self.done = true;
            return false;
        }
        if self.heard_ms >= WAKE_TAIL_MS + PAUSE_MS {
            self.done = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: [i16; 320] = [0; 320]; // 20 ms at 16 kHz

    fn run(cue: &mut PauseCue, frames: usize, event_at: Option<usize>) -> Vec<usize> {
        (0..frames)
            .filter(|&i| {
                let e = if Some(i) == event_at {
                    VadEvent::SpeechStart
                } else {
                    VadEvent::None
                };
                cue.push(&FRAME, e)
            })
            .collect()
    }

    #[test]
    fn a_pause_after_the_name_plays_the_cue_once() {
        let mut cue = PauseCue::new(16_000);
        let fired = run(&mut cue, 200, None);
        // 750 ms = frame 37 (0-based).
        assert_eq!(fired, vec![37]);
    }

    #[test]
    fn talking_on_in_one_breath_stays_silent() {
        let mut cue = PauseCue::new(16_000);
        assert!(run(&mut cue, 200, Some(15)).is_empty());
    }

    #[test]
    fn the_end_of_the_wake_word_is_not_talking_on() {
        // A speech start inside the first 150 ms is the tail of "Juniper".
        let mut cue = PauseCue::new(16_000);
        assert_eq!(run(&mut cue, 200, Some(3)), vec![37]);
    }

    #[test]
    fn speech_after_the_cue_changes_nothing() {
        let mut cue = PauseCue::new(16_000);
        assert_eq!(run(&mut cue, 200, Some(100)), vec![37]);
    }
}
