//! The hands-free loop's per-chunk gate ([`Voice::gate`]): what one microphone
//! chunk means (nothing, the wake word, or the start of a follow-up), and the
//! buffers kept between chunks ([`Ears`]). Kept apart from the loop so it can
//! be tested without a microphone or an enrolled wake word ([`Wake`]).
//!
//! The loop **yields** while the Talk button records or a spoken approval
//! listens (`approve::Floor` open): the wake detector, the follow-up VAD and
//! its buffer are reset and nothing is decided, so an answer ("Juniper, yes")
//! is never also a wake word, a follow-up or a command. While a question only
//! plays (the floor is not open) the wake word still interrupts it.
//!
//! Our own voice (`echo.rs`): while a line or cue plays and for the echo
//! tail after its real end, no speech starts a follow-up or a carry-on, and
//! their pre-roll ([`Ears::prefix_clean`]) holds nothing from then. A wake
//! detection while a line naming the wake word plays, or in its tail, is
//! [`Decision::OwnWake`]; as that guard ends the detector is reset, so the
//! end of our own word never fires afterwards.

use super::Voice;
use super::gate::{self, Decision};
use cc_audio::wake::WakeDetector;
use cc_audio::{Vad, VadConfig, VadEvent};
use cc_core::traits::AudioClip;
use std::collections::VecDeque;
use std::time::Duration;

/// Audio kept from just before the wake word fired or follow-up speech started. The
/// detector fires a moment after the phrase ends, so this holds the first words of
/// a command said in the same breath. Leftovers of the phrase are stripped later.
const PRE_ROLL_MS: usize = 800;
/// Audio checked by whisper when the detector fires: long enough to hold the whole
/// phrase plus the detector's delay.
const VERIFY_MS: usize = 1600;
/// After our own voice or a cue stops, the room may still echo it this long.
pub(super) const ECHO_TAIL: Duration = super::echo::ECHO_TAIL;

/// The wake word detector, as the gate uses it.
pub(super) trait Wake {
    /// Feed one chunk; the score when the wake word was heard.
    fn push(&mut self, chunk: &[i16]) -> Option<f32>;
    fn reset(&mut self);
    /// The enrolled phrase ("juniper").
    fn phrase(&self) -> &str;
}

impl Wake for WakeDetector {
    fn push(&mut self, chunk: &[i16]) -> Option<f32> {
        WakeDetector::push(self, chunk)
    }
    fn reset(&mut self) {
        WakeDetector::reset(self)
    }
    fn phrase(&self) -> &str {
        WakeDetector::phrase(self)
    }
}

/// What the hands-free loop keeps between chunks.
pub(super) struct Ears {
    cfg: VadConfig,
    frame: usize,
    pre_roll: usize,
    verify_len: usize,
    vad: Vad,
    /// Follow-up audio not yet a whole VAD frame.
    pending: Vec<i16>,
    /// The last [`PRE_ROLL_MS`]: the start of a command or follow-up.
    recent: VecDeque<i16>,
    /// The last [`VERIFY_MS`]: what whisper checks a wake word against.
    window: VecDeque<i16>,
    was_following: bool,
    /// The last chunk was in a guarded line's time (`echo.rs`).
    was_guarded: bool,
    /// Samples at the end of `recent` kept since our own sound ended.
    clean: usize,
}

impl Ears {
    pub fn new(cfg: VadConfig) -> Self {
        let rate = cfg.sample_rate as usize;
        let pre_roll = rate * PRE_ROLL_MS / 1000;
        let verify_len = rate * VERIFY_MS / 1000;
        Self {
            cfg,
            frame: (rate / 50).max(1),
            pre_roll,
            verify_len,
            vad: Vad::new(cfg),
            pending: Vec::new(),
            recent: VecDeque::with_capacity(pre_roll * 2),
            window: VecDeque::with_capacity(verify_len * 2),
            was_following: false,
            was_guarded: false,
            clean: 0,
        }
    }

    /// The start of what was just said (pre-roll), our own voice and all:
    /// for the wake word, whose command [`gate::after_wake`] cleans.
    pub fn prefix(&self) -> Vec<i16> {
        self.recent.iter().copied().collect()
    }

    /// The pre-roll captured since our own sound and its echo ended: the
    /// start of a follow-up or a carry-on, never our words.
    pub fn prefix_clean(&self) -> Vec<i16> {
        let skip = self.recent.len().saturating_sub(self.clean);
        self.recent.iter().skip(skip).copied().collect()
    }

    /// What whisper checks a wake word against.
    pub fn heard(&self) -> AudioClip {
        AudioClip {
            samples: self.window.iter().copied().collect(),
            sample_rate: self.cfg.sample_rate,
        }
    }

    /// Forget the wake word's audio (a look-alike was ignored).
    pub fn forget(&mut self) {
        self.recent.clear();
        self.window.clear();
        self.clean = 0;
    }

    /// After a command or follow-up was taken: start afresh.
    pub fn restart(&mut self, following: bool) {
        self.forget();
        self.pending.clear();
        self.vad = Vad::new(self.cfg);
        self.was_following = following;
    }

    /// Keep `chunk`; `own`: our own sound may be in it.
    fn keep(&mut self, chunk: &[i16], own: bool) {
        self.recent.extend(chunk.iter().copied());
        while self.recent.len() > self.pre_roll {
            self.recent.pop_front();
        }
        self.clean = if own {
            0
        } else {
            (self.clean + chunk.len()).min(self.recent.len())
        };
        self.window.extend(chunk.iter().copied());
        while self.window.len() > self.verify_len {
            self.window.pop_front();
        }
    }
}

impl Voice {
    /// Whether the hands-free loop gives the microphone up now: the Talk
    /// button records, or a spoken approval listens for its answer.
    fn yields(&self) -> bool {
        self.button_listening() || self.floor.is_open()
    }

    /// One chunk through the hands-free gate: what it means, and the wake
    /// word's score when it fired. While the loop [`yields`](Self::yields)
    /// the detector and the follow-up VAD are reset and it means nothing.
    pub(super) fn gate(
        &self,
        ears: &mut Ears,
        wake: &mut impl Wake,
        chunk: &[i16],
    ) -> (Decision, Option<f32>) {
        if self.yields() {
            wake.reset();
            ears.pending.clear();
            ears.vad = Vad::new(ears.cfg);
            ears.was_following = false;
            return (Decision::Nothing, None);
        }
        // Our own sound, or its echo just after (`echo.rs`).
        let speaking = self.hears_itself();
        let guarded = self.own_guarded();
        if ears.was_guarded && !guarded {
            // The guard ends: what the detector holds is our own word.
            wake.reset();
        }
        ears.was_guarded = guarded;
        let score = wake.push(chunk);
        if speaking {
            // Our own voice or a cue, and its echo just after: never him
            // going on with his command. The tail runs from our sound's
            // real end, once.
            let end = self.own_sound_end();
            self.carry.lock().unwrap().cue_until(end + ECHO_TAIL);
        }
        let carrying = self.carry_on_open();
        let in_follow_up = self.in_follow_up();
        if ears.was_following && !in_follow_up && !speaking {
            // The window ran out with nothing for us: back to the wake word.
            self.state(self.rest_state());
        }
        ears.was_following = in_follow_up;
        let mut speech_started = false;
        if (in_follow_up || carrying) && !speaking {
            ears.pending.extend_from_slice(chunk);
            while ears.pending.len() >= ears.frame {
                let f: Vec<i16> = ears.pending.drain(..ears.frame).collect();
                speech_started |= ears.vad.push(&f) == VadEvent::SpeechStart;
            }
        } else {
            ears.pending.clear();
            ears.vad = Vad::new(ears.cfg);
        }
        ears.keep(chunk, speaking);
        // Just after a command, speech carries it on; the follow-up check
        // is for speech after a reply.
        let window = if carrying {
            gate::Window::CarryOn
        } else if in_follow_up {
            gate::Window::FollowUp
        } else {
            gate::Window::Closed
        };
        let decision = gate::decide(score.is_some(), speech_started, speaking, guarded, window);
        (decision, score)
    }
}

#[cfg(test)]
#[path = "ears_tests.rs"]
mod tests;
