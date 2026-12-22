//! Where a turn's time goes, as he feels it: one `turn timing:` line per
//! foreground turn, built from fixed labels and numbers only (never his words,
//! a window title, a key or an error's text), and the reader that sums such
//! lines up for a `timings` command ([`summary`]).
//!
//! The record ([`TurnTiming`]) is filled by the assistant (`cc_assistant::timing::
//! TurnClock`); each step's split ([`StepTimes`]) comes from the agent loop through
//! `Confirmer::step_timed`.

pub mod summary;

use std::time::Duration;

/// How a turn timing line starts (a problem report keeps such lines).
pub const PREFIX: &str = "turn timing: ";

/// One step's time, split so deliberate pauses are never read as slow input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StepTimes {
    /// Waiting for the model's reply.
    pub model: Duration,
    /// Carrying the step out (input, a tool, pointing), pauses and questions apart.
    pub act: Duration,
    /// Deliberate waits: the pace's pause before input (or the step's
    /// announcement starting, `Confirmer::before_input`) and the settle after it.
    pub paced: Duration,
    /// Waiting for the user to answer a card or a spoken question about the step.
    pub review: Duration,
}

/// One foreground turn, from the wake word (or Talk, or a typed request) to its
/// end. Every field but `id`, `steps` and `total` is left out of the line when
/// it is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnTiming {
    /// Counts the session's foreground turns from 1.
    pub id: u64,
    /// The local wake word double check.
    pub wake_check: Option<Duration>,
    /// Wake word detection to the listening cue (Listening shown).
    pub wake_to_listening: Option<Duration>,
    /// The first round of speech to text, by the engine that heard it
    /// (`"openai"`, `"whisper"`: a fixed label), not counting extra listening
    /// or the turn check.
    pub stt: Option<(&'static str, Duration)>,
    /// Listening on after the first round: he went on talking, or a thinking pause.
    pub more_listening: Option<Duration>,
    /// The "done, or just thinking?" check, all rounds together.
    pub turn_check: Option<Duration>,
    /// The "was that meant for me?" check on a follow-up.
    pub follow_up_check: Option<Duration>,
    /// End of speech to the transcript being submitted, everything included.
    pub speech_end_to_transcript: Option<Duration>,
    /// Submitted to the turn starting.
    pub queued: Option<Duration>,
    /// Submitted (or started, when typed) to the model's first token.
    pub first_token: Option<Duration>,
    /// Submitted (or started) to the first audio he hears for this turn.
    pub first_audio: Option<Duration>,
    /// The headline: end of speech to the first audio.
    pub speech_end_to_first_audio: Option<Duration>,
    /// Steps the turn took.
    pub steps: usize,
    /// The steps' parts, summed.
    pub parts: StepTimes,
    /// Started to finished.
    pub total: Duration,
}

impl TurnTiming {
    /// `turn timing: id 3, wake check 400 ms, wake to listening 20 ms, stt openai
    /// 640 ms, more listening 0 ms, turn check 210 ms, follow-up check 300 ms, speech end to transcript
    /// 900 ms, queued 2 ms, first token 1400 ms, first audio 1900 ms, speech end to
    /// first audio 2800 ms, steps 2, model 2300 ms, act 140 ms, paced 1550 ms,
    /// review 0 ms, total 4100 ms`: in this order, `None` fields left out,
    /// `steps` a count, everything else whole milliseconds.
    pub fn line(&self) -> String {
        todo!("turn timing line")
    }
}
