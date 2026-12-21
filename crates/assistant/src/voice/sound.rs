//! What the voice makes heard, observable without audio devices (SPEC §5.2).
//!
//! Every spoken line and every state tone is told to the session's [`Sounds`]
//! (`Parts::sounds`, `None` in the binaries) when the voice decides to make it
//! heard: a line when it is handed to the speech queue (replies, narration,
//! failures, "Still working on it."), whether or not a speaker exists, as long
//! as replies are spoken at all (`voice.speak_replies`, `voice.mode` not off);
//! a tone in `Voice::chime`, before the speaker check, only when `voice.cues`
//! is on and `cue_volume > 0`. Tests read them back with [`RecordingSounds`]:
//! which tones played, in what order with the lines, and how often.

use std::sync::Mutex;

/// The state sounds (`cc_audio::tones`), one per state the user must be able
/// to tell apart by ear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Listening for a command (after the wake word, or the mic button).
    Listening,
    /// The end of the user's utterance was accepted.
    Heard,
    /// A turn has started and nothing is being said (once, never looping).
    Working,
    /// A question waits for a spoken answer (spoken approvals).
    Waiting,
    /// "I didn't catch that", and the end of a silent action.
    Done,
    /// A foreground turn ended in failure (just before the spoken failure line).
    Failed,
    /// Stop took effect (once per stop).
    Stopped,
}

impl Tone {
    /// Only with `voice.state_cues` (the eyes-free profile): the tones added
    /// to tell the state by ear. The others are the sounds an install has
    /// always made. `Stopped` is both: after a spoken "stop" to a question it
    /// always played; on the Stop key it is new (`Voice::stop_key_cue`).
    pub fn tells_state(self) -> bool {
        matches!(self, Self::Heard | Self::Working | Self::Failed)
    }
}

/// One thing made heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    Tone(Tone),
    /// A spoken line, as handed to the voice.
    Line(String),
}

/// Told every sound the voice makes heard.
pub trait Sounds: Send + Sync {
    fn heard(&self, sound: Sound);
}

/// [`Sounds`] that keeps them all, for tests.
#[derive(Default)]
pub struct RecordingSounds(Mutex<Vec<Sound>>);

impl RecordingSounds {
    /// Everything so far, in order.
    pub fn all(&self) -> Vec<Sound> {
        self.0.lock().unwrap().clone()
    }

    /// The tones so far, in order.
    pub fn tones(&self) -> Vec<Tone> {
        self.all()
            .into_iter()
            .filter_map(|s| match s {
                Sound::Tone(t) => Some(t),
                Sound::Line(_) => None,
            })
            .collect()
    }

    /// The spoken lines so far, in order.
    pub fn lines(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|s| match s {
                Sound::Line(l) => Some(l),
                Sound::Tone(_) => None,
            })
            .collect()
    }

    /// How often `tone` played.
    pub fn count(&self, tone: Tone) -> usize {
        self.tones().iter().filter(|&&t| t == tone).count()
    }
}

impl Sounds for RecordingSounds {
    fn heard(&self, sound: Sound) {
        self.0.lock().unwrap().push(sound);
    }
}
