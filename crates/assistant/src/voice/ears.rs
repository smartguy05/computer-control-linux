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
use std::time::{Duration, Instant};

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
}

impl Wake for WakeDetector {
    fn push(&mut self, chunk: &[i16]) -> Option<f32> {
        WakeDetector::push(self, chunk)
    }
    fn reset(&mut self) {
        WakeDetector::reset(self)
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
            // going on with his command.
            self.carry
                .lock()
                .unwrap()
                .cue_until(Instant::now() + ECHO_TAIL);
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
mod tests {
    use super::*;
    use cc_core::config::{Config, VoiceMode};
    use std::sync::Arc;

    /// A wake detector that fires on every chunk, counting resets.
    #[derive(Default)]
    struct Always {
        resets: usize,
    }

    impl Wake for Always {
        fn push(&mut self, _chunk: &[i16]) -> Option<f32> {
            Some(0.9)
        }
        fn reset(&mut self) {
            self.resets += 1;
        }
    }

    /// Never fires.
    struct Never;

    impl Wake for Never {
        fn push(&mut self, _chunk: &[i16]) -> Option<f32> {
            None
        }
        fn reset(&mut self) {}
    }

    fn voice() -> Arc<Voice> {
        let mut cfg = Config::default();
        cfg.voice.mode = VoiceMode::Pipeline;
        cfg.voice.wake = true;
        cfg.voice.output_device = "no such speaker (test)".into();
        let v = Voice::new(
            &cfg,
            async_channel::unbounded().0,
            Arc::new(crate::NoSecrets),
        );
        // The same phrase whatever is enrolled on this machine.
        *v.own.lock().unwrap() = super::super::echo::OwnVoice::new(Some("juniper"));
        v
    }

    fn loud() -> Vec<i16> {
        (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect()
    }

    fn follow_up_open(v: &Voice) {
        *v.follow_up_until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
    }

    #[test]
    fn the_wake_word_is_heard_when_no_question_listens() {
        let v = voice();
        let mut ears = Ears::new(v.vad_config());
        let (d, score) = v.gate(&mut ears, &mut Always::default(), &loud());
        assert_eq!((d, score), (Decision::Wake, Some(0.9)));
    }

    #[test]
    fn a_question_that_only_asks_leaves_the_wake_word_working() {
        let v = voice();
        let _asking = v.floor.asking();
        let mut ears = Ears::new(v.vad_config());
        let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
        assert_eq!(d, Decision::Wake, "the wake word can cut the question off");
    }

    #[test]
    fn while_a_question_listens_nothing_is_a_wake_word_or_a_follow_up() {
        let v = voice();
        follow_up_open(&v);
        let mut ears = Ears::new(v.vad_config());
        let mut wake = Always::default();
        let open = v.floor.open();
        for _ in 0..50 {
            let (d, score) = v.gate(&mut ears, &mut wake, &loud());
            assert_eq!((d, score), (Decision::Nothing, None));
        }
        assert_eq!(wake.resets, 50, "the detector is reset on every chunk");
        assert!(ears.pending.is_empty() && !ears.vad.is_speaking());
        assert!(!ears.was_following);
        drop(open);
        // Speech in the follow-up window after the question counts again.
        let started =
            (0..50).any(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::FollowUp);
        assert!(started, "a follow-up after the question is heard");
    }

    fn carry_on_open(v: &Voice) {
        let mut c = super::super::carry_on::CarryOn::new(Duration::from_secs(60));
        c.sent("open my email", Instant::now());
        *v.carry.lock().unwrap() = c;
    }

    #[test]
    fn speech_just_after_a_command_carries_it_on() {
        let v = voice();
        carry_on_open(&v);
        let mut ears = Ears::new(v.vad_config());
        let carried =
            (0..50).any(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::CarryOn);
        assert!(carried);
        // Without the window: only the wake word.
        let v = voice();
        let mut ears = Ears::new(v.vad_config());
        assert!((0..50).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
    }

    #[test]
    fn our_own_voice_and_its_echo_never_carry_a_command_on() {
        let v = voice();
        carry_on_open(&v);
        let mut ears = Ears::new(v.vad_config());
        v.talking.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!((0..50).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
        // Just after it stops, the room still echoes it.
        v.talking.store(false, std::sync::atomic::Ordering::SeqCst);
        assert!((0..15).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
        assert!(!v.carry_on_open(), "deaf for the echo");
    }

    /// A wake detector that fires on every chunk once `fire` is set.
    #[derive(Default)]
    struct Counting {
        fire: bool,
        resets: usize,
    }

    impl Wake for Counting {
        fn push(&mut self, _chunk: &[i16]) -> Option<f32> {
            self.fire.then_some(0.9)
        }
        fn reset(&mut self) {
            self.resets += 1;
        }
    }

    fn line(v: &Voice, text: &str) {
        v.own.lock().unwrap().began();
        v.own.lock().unwrap().text(text);
        v.talking.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn line_ends(v: &Voice, at: Instant) {
        v.talking.store(false, std::sync::atomic::Ordering::SeqCst);
        v.own.lock().unwrap().ended(at);
    }

    #[test]
    fn the_wake_word_in_our_own_line_never_wakes_us() {
        let v = voice();
        let mut ears = Ears::new(v.vad_config());
        line(&v, "Hello! Just say Juniper when you need me.");
        let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
        assert_eq!(d, Decision::OwnWake, "while it plays");
        // Its real end was just now: the room still rings.
        line_ends(&v, Instant::now());
        let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
        assert_eq!(d, Decision::OwnWake, "in the echo tail");
    }

    #[test]
    fn a_line_without_the_wake_word_is_still_cut_off_by_it() {
        let v = voice();
        let mut ears = Ears::new(v.vad_config());
        line(&v, "It is sunny all day today.");
        let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
        assert_eq!(d, Decision::Wake, "the barge-in stays");
    }

    #[test]
    fn the_detector_forgets_our_own_word_when_the_guard_ends() {
        let v = voice();
        let mut ears = Ears::new(v.vad_config());
        let mut wake = Counting::default();
        line(&v, "Say Juniper when you need me.");
        v.gate(&mut ears, &mut wake, &loud());
        assert_eq!(wake.resets, 0);
        // The line's guard is over (it ended more than the tail ago).
        line_ends(&v, Instant::now() - super::super::echo::ECHO_TAIL);
        v.gate(&mut ears, &mut wake, &loud());
        assert_eq!(wake.resets, 1, "reset once, as the guard ends");
        v.gate(&mut ears, &mut wake, &loud());
        assert_eq!(wake.resets, 1, "only once");
        wake.fire = true;
        let (d, _) = v.gate(&mut ears, &mut wake, &loud());
        assert_eq!(d, Decision::Wake, "his own wake word after it counts");
    }

    #[test]
    fn our_echo_just_after_a_reply_is_never_a_follow_up() {
        let v = voice();
        follow_up_open(&v);
        let mut ears = Ears::new(v.vad_config());
        line(&v, "It is 3 PM.");
        line_ends(&v, Instant::now());
        // 300 ms of loud echo right after the real end.
        assert!(
            (0..15).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing),
            "the echo tail is not him"
        );
    }

    #[test]
    fn a_follow_up_prefix_never_holds_our_own_voice() {
        let v = voice();
        let mut ears = Ears::new(v.vad_config());
        line(&v, "It is 3 PM.");
        for _ in 0..40 {
            v.gate(&mut ears, &mut Never, &loud());
        }
        assert!(
            !ears.prefix().is_empty(),
            "the wake word's pre-roll keeps it"
        );
        assert!(ears.prefix_clean().is_empty(), "nothing of him yet");
        // The line and its tail are over.
        line_ends(&v, Instant::now() - super::super::echo::ECHO_TAIL);
        v.gate(&mut ears, &mut Never, &vec![7; 320]);
        assert_eq!(ears.prefix_clean(), vec![7; 320], "only what came after");
    }

    #[test]
    fn a_spoken_approval_listening_is_never_a_carry_on() {
        let v = voice();
        carry_on_open(&v);
        let mut ears = Ears::new(v.vad_config());
        let _open = v.floor.open();
        assert!((0..50).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
    }
}
