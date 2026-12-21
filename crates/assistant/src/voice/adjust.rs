//! Spoken adjustments handled without a model call (SPEC §5.1): "talk slower",
//! "faster", "louder", "quieter", "say that again", "shorter answers".
//!
//! [`voice_command`] is pure phrase matching: the whole utterance must be the
//! command (polite filler and the assistant's name aside), so "play it louder
//! on YouTube", "make the text bigger" or "say that again in French" stay
//! ordinary requests. The session interceptor asks it after the spoken
//! questions (an open approval or report question always gets the words
//! first) and never while one is asked.
//!
//! The changes last for the session only ([`Tuning`]); the config file is never
//! written. "Shorter answers" adds a line to the user message of later
//! requests, never to the system prompt (it stays cacheable).

/// A spoken adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceCommand {
    Slower,
    Faster,
    Louder,
    Quieter,
    /// Repeat the last spoken reply.
    Repeat,
    /// Keep answers short from now on.
    Shorter,
}

/// The command `text` is, if it is one.
pub fn voice_command(text: &str) -> Option<VoiceCommand> {
    let _ = text;
    todo!("voice_command")
}

/// One step of "slower" / "faster".
pub const RATE_STEP: f32 = 0.1;
/// One step of "louder" / "quieter" (output gain).
pub const GAIN_STEP: f32 = 0.25;
/// The output gain's safe range.
pub const GAIN_RANGE: (f32, f32) = (0.25, 2.0);

/// The session's spoken adjustments.
#[derive(Debug, Clone, PartialEq)]
pub struct Tuning {
    /// Speaking rate, within `cc_core::traits::RATE_RANGE`.
    pub rate: f32,
    /// Output gain on everything played, within [`GAIN_RANGE`].
    pub gain: f32,
    /// "Shorter answers" was asked for.
    pub short: bool,
}

impl Tuning {
    /// Starting from the config: `voice.speech_rate` (clamped), gain 1.0.
    pub fn new(rate: f32) -> Self {
        let _ = rate;
        todo!("Tuning::new")
    }

    /// Apply `command` and return what to say ("Okay, I'll speak more slowly.",
    /// or that it is already as slow as it goes). `None` for
    /// [`VoiceCommand::Repeat`], which changes nothing.
    pub fn apply(&mut self, command: VoiceCommand) -> Option<String> {
        let _ = command;
        todo!("Tuning::apply")
    }
}

#[cfg(test)]
#[path = "adjust_tests.rs"]
mod tests;
