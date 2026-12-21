//! The seam between spoken approvals and the audio: say a line and wait until it
//! has been heard; listen for one answer. The real one is
//! [`VoiceHearing`](super::VoiceHearing) (the session's `Voice`, its speech queue
//! and `MicHub`); tests use [`ScriptedHearing`](super::ScriptedHearing), so the
//! dialogue and the confirmer are tested without audio devices.

use async_trait::async_trait;
use std::time::Duration;

/// What listening for one answer gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// The raw transcript (punctuation kept, wake word not removed) of one
    /// utterance whose speech started after the window opened (playback end +
    /// [`GUARD`](super::window::GUARD)).
    Said(String),
    /// Nobody started speaking within the window.
    Nothing,
    /// The microphone or speech recognition failed (the reason, for the log).
    Failed(String),
}

/// How saying a line went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Played {
    /// It played completely, to the very end.
    Whole,
    /// The user cut it off (the wake word, the mic button) before or while it
    /// played: they may have heard only part of it.
    Cut,
    /// It could not be played (no speaker, voice off, synthesis failed part of
    /// the way): the user did not hear it, or not all of it.
    Unplayed,
}

/// Speaking and listening for spoken approvals.
#[async_trait]
pub trait Hearing: Send + Sync {
    /// Say `line` through the speech queue (after any narration or reply already
    /// playing, never over it) and return once playback has **completely**
    /// finished. Anything but [`Played::Whole`] means the user may not have
    /// heard all of it.
    async fn say(&self, line: &str) -> Played;

    /// Play the `waiting` tone, then listen without the wake word for at most
    /// `window` for one answer. Audio from before playback end + `GUARD`,
    /// including the tone and anything said while the assistant spoke, never
    /// counts. Cancel-safe: dropping the future stops listening at once.
    async fn listen(&self, window: Duration) -> Heard;

    /// The turn was stopped by voice: play the `stopped` tone (or a short spoken
    /// confirmation).
    fn stopped(&self);
}
