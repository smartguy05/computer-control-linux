//! The turn clock: joins the voice's stamps (wake word, listening, end of
//! speech, transcript, first audio) and the agent's (start, first token, each
//! step, finish) into one [`TurnTiming`] per foreground turn, which the session
//! logs as its `turn timing:` line. Instants are passed in, so it is pure.
//!
//! The voice stamps a command before it is submitted; they belong to the next
//! foreground turn that starts. A command never submitted (noise, a rejected
//! wake word) is [`dropped`](TurnClock::dropped), so its stamps never reach a
//! later typed request. Background and extra assistants are never timed here.

use cc_core::timing::{StepTimes, TurnTiming};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Shared by the voice and the session's event fan-out. Cheap to clone.
#[derive(Clone, Default)]
pub struct TurnClock {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {}

impl TurnClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// The wake word was detected.
    pub fn wake_heard(&self, at: Instant) {
        let _ = (at, &self.inner);
        todo!("TurnClock::wake_heard")
    }

    /// The local wake word double check took `took`.
    pub fn wake_checked(&self, took: Duration) {
        let _ = took;
        todo!("TurnClock::wake_checked")
    }

    /// Listening began (the pill shows Listening; the listening cue).
    pub fn listening(&self, at: Instant) {
        let _ = at;
        todo!("TurnClock::listening")
    }

    /// He stopped talking (the end of the first recording).
    pub fn speech_ended(&self, at: Instant) {
        let _ = at;
        todo!("TurnClock::speech_ended")
    }

    /// One round of speech to text by `engine` took `took`. Only the first
    /// round of a command counts as `stt`; later rounds are ignored here.
    pub fn transcribed(&self, engine: &'static str, took: Duration) {
        let _ = (engine, took);
        todo!("TurnClock::transcribed")
    }

    /// Listening on after the first round (he went on talking, a thinking pause).
    pub fn listened_more(&self, took: Duration) {
        let _ = took;
        todo!("TurnClock::listened_more")
    }

    /// One turn check took `took` (summed over a command).
    pub fn turn_checked(&self, took: Duration) {
        let _ = took;
        todo!("TurnClock::turn_checked")
    }

    /// The follow-up's "meant for me?" check took `took`.
    pub fn follow_up_checked(&self, took: Duration) {
        let _ = took;
        todo!("TurnClock::follow_up_checked")
    }

    /// The transcript was submitted.
    pub fn submitted(&self, at: Instant) {
        let _ = at;
        todo!("TurnClock::submitted")
    }

    /// The command was not submitted: forget its stamps.
    pub fn dropped(&self) {
        todo!("TurnClock::dropped")
    }

    /// The foreground turn started (`AgentEvent::Started` of worker 0).
    pub fn started(&self, at: Instant) {
        let _ = at;
        todo!("TurnClock::started")
    }

    /// A token of the answer arrived (only the first counts).
    pub fn first_token(&self, at: Instant) {
        let _ = at;
        todo!("TurnClock::first_token")
    }

    /// Audio for this turn started playing (only the first counts; not
    /// "Still working on it.").
    pub fn first_audio(&self, at: Instant) {
        let _ = at;
        todo!("TurnClock::first_audio")
    }

    /// One step of the turn is over.
    pub fn step(&self, times: &StepTimes) {
        let _ = times;
        todo!("TurnClock::step")
    }

    /// The turn ended: its record, and a fresh start for the next one. `None`
    /// when no turn was started.
    pub fn finished(&self, at: Instant) -> Option<TurnTiming> {
        let _ = at;
        todo!("TurnClock::finished")
    }
}
