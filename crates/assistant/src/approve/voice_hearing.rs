//! [`VoiceHearing`]: the real [`Hearing`], over the session's `Voice`.
//!
//! - `say` goes through the voice's speech queue (so it never talks over
//!   narration or a reply, and they wait for it) and returns once the speaker
//!   has finished playing; false when nothing could be played.
//! - `listen` subscribes to the shared `MicHub`, plays the `waiting` tone, waits
//!   for it to finish, then [`window::discard_until`](super::window::discard_until)
//!   playback end + 300 ms, records one utterance whose speech starts after that
//!   ([`window::Onset`](super::window::Onset) over the VAD, `record.rs`) within
//!   the window, and transcribes it with the voice's whisper. The raw transcript
//!   is returned. Audio heard while the assistant speaks again is dropped.
//! - `stopped` plays the `stopped` tone (`voice/approval.rs`).
//!
//! Not unit-tested (audio devices); the timing rule is tested in `window.rs`
//! and the loop over [`ScriptedHearing`](super::ScriptedHearing).

use super::hearing::{Heard, Hearing};
use crate::voice::Voice;
use async_trait::async_trait;
use std::sync::Arc;
use std::time::Duration;

/// Spoken approvals through the session's voice, speaker and microphone.
pub struct VoiceHearing {
    voice: Arc<Voice>,
}

impl VoiceHearing {
    pub fn new(voice: Arc<Voice>) -> Self {
        Self { voice }
    }
}

#[async_trait]
impl Hearing for VoiceHearing {
    async fn say(&self, line: &str) -> bool {
        self.voice.ask_aloud(line).await
    }

    async fn listen(&self, window: Duration) -> Heard {
        self.voice.approval_answer(window).await
    }

    fn stopped(&self) {
        self.voice.stopped_cue();
    }
}
