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
    let words = core_words(text);
    let said = words.join(" ");
    PHRASES
        .iter()
        .find(|(_, phrases)| phrases.contains(&said.as_str()))
        .map(|(command, _)| *command)
}

/// The whole commands, after [`core_words`].
const PHRASES: &[(VoiceCommand, &[&str])] = &[
    (
        VoiceCommand::Slower,
        &[
            "slower",
            "talk slower",
            "speak slower",
            "slow down",
            "more slowly",
            "speak more slowly",
            "talk more slowly",
            "speak slowly",
            "talk slowly",
        ],
    ),
    (
        VoiceCommand::Faster,
        &[
            "faster",
            "talk faster",
            "speak faster",
            "quicker",
            "speak quicker",
            "talk quicker",
            "speak more quickly",
            "talk more quickly",
            "speed up",
        ],
    ),
    (
        VoiceCommand::Louder,
        &["louder", "speak up", "speak louder", "talk louder"],
    ),
    (
        VoiceCommand::Quieter,
        &[
            "quieter",
            "not so loud",
            "too loud",
            "speak quieter",
            "talk quieter",
            "speak more quietly",
            "softer",
            "speak softer",
        ],
    ),
    (
        VoiceCommand::Repeat,
        &[
            "say that again",
            "say it again",
            "repeat that",
            "repeat it",
            "repeat yourself",
            "what did you say",
            "pardon",
            "come again",
        ],
    ),
    (
        VoiceCommand::Shorter,
        &[
            "shorter answers",
            "shorter replies",
            "keep it short",
            "keep it brief",
            "keep your answers short",
            "be brief",
        ],
    ),
];

/// Polite openings dropped before matching ("could you …", "okay, …").
const OPENINGS: &[&str] = &[
    "could you",
    "can you",
    "would you",
    "will you",
    "please",
    "okay",
    "ok",
    "oh",
    "um",
    "uh",
];
/// Polite endings dropped before matching ("…, please").
const ENDINGS: &[&str] = &["please", "thanks", "thank you"];
/// Softeners dropped anywhere ("a bit faster").
const SOFTENERS: &[&str] = &["a bit", "a little", "a lot", "bit", "little", "even"];

/// The folded words of `text`: lower case, punctuation gone, an address
/// ("Juniper, …": one word before a comma) and polite words dropped.
fn core_words(text: &str) -> Vec<String> {
    let text = text.trim();
    let text = match text.split_once(',') {
        Some((first, rest)) if first.split_whitespace().count() == 1 => rest,
        _ => text,
    };
    let mut words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '\'')
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let starts = |words: &[String], p: &str| {
        let p: Vec<&str> = p.split(' ').collect();
        words.len() >= p.len() && words.iter().zip(&p).all(|(w, p)| w == p)
    };
    while let Some(p) = OPENINGS.iter().find(|p| starts(&words, p)) {
        words.drain(..p.split(' ').count());
    }
    while let Some(p) = ENDINGS.iter().find(|p| {
        let n = p.split(' ').count();
        words.len() >= n && starts(&words[words.len() - n..], p)
    }) {
        let n = p.split(' ').count();
        words.truncate(words.len() - n);
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        match SOFTENERS.iter().find(|p| starts(&words[i..], p)) {
            Some(p) => i += p.split(' ').count(),
            None => {
                out.push(words[i].clone());
                i += 1;
            }
        }
    }
    out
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
        Self {
            rate: cc_core::traits::rate::clamp(rate),
            gain: 1.0,
            short: false,
        }
    }

    /// Apply `command` and return what to say ("Okay, I'll speak more slowly.",
    /// or that it is already as slow as it goes). `None` for
    /// [`VoiceCommand::Repeat`], which changes nothing.
    pub fn apply(&mut self, command: VoiceCommand) -> Option<String> {
        use cc_core::traits::RATE_RANGE;
        let line = match command {
            VoiceCommand::Slower => {
                if step(&mut self.rate, -RATE_STEP, RATE_RANGE) {
                    "Okay, I'll speak more slowly."
                } else {
                    "I'm already speaking as slowly as I can."
                }
            }
            VoiceCommand::Faster => {
                if step(&mut self.rate, RATE_STEP, RATE_RANGE) {
                    "Okay, I'll speak a little faster."
                } else {
                    "I'm already speaking as fast as I can."
                }
            }
            VoiceCommand::Louder => {
                if step(&mut self.gain, GAIN_STEP, GAIN_RANGE) {
                    "Okay, a little louder."
                } else {
                    "I'm already as loud as I can safely be."
                }
            }
            VoiceCommand::Quieter => {
                if step(&mut self.gain, -GAIN_STEP, GAIN_RANGE) {
                    "Okay, a little quieter."
                } else {
                    "I'm already as quiet as I go."
                }
            }
            VoiceCommand::Repeat => return None,
            VoiceCommand::Shorter => {
                self.short = true;
                "Okay, I'll keep my answers short."
            }
        };
        Some(line.to_string())
    }
}

/// Move `value` by `by` within `range`, rounded to hundredths. False when it
/// was already at that end.
fn step(value: &mut f32, by: f32, range: (f32, f32)) -> bool {
    let next = (((*value + by) * 100.0).round() / 100.0).clamp(range.0, range.1);
    if (next - *value).abs() < 1e-6 {
        return false;
    }
    *value = next;
    true
}

impl Tuning {
    /// The line added to the user message of later requests, if any.
    pub fn request_note(&self) -> Option<&'static str> {
        self.short
            .then_some("(The user asked for short answers: answer in one or two sentences.)")
    }
}

#[cfg(test)]
#[path = "adjust_tests.rs"]
mod tests;
