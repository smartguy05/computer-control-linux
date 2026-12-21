//! [`VoiceHearing`]: the real [`Hearing`], over the session's `Voice`.
//!
//! - `say` goes through the voice's speech queue (so it never talks over
//!   narration or a reply, and they wait for it) and returns once the speaker
//!   has finished playing (`Played::Whole`); cut off by the user, or not
//!   played (wholly), otherwise.
//! - `listen` subscribes to the shared `MicHub`, plays the `waiting` tone and
//!   runs [`listen_on`](super::listen_on): wait for the tone to finish, drop
//!   everything until then + 300 ms, record one utterance whose speech starts
//!   after a quiet in the window, and transcribe it with the voice's whisper.
//!   The raw transcript is returned. Audio heard while the assistant speaks
//!   again is dropped.
//! - `stopped` plays the `stopped` tone (`voice/approval.rs`).
//!
//! This wrapper is not unit-tested (audio devices); the timing rule is tested
//! in `listen.rs` and `window.rs`, and the dialogue over
//! [`ScriptedHearing`](super::ScriptedHearing).

use super::hearing::{Heard, Hearing, Played};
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
    async fn say(&self, line: &str) -> Played {
        self.voice.ask_aloud(line).await
    }

    async fn listen(&self, window: Duration) -> Heard {
        self.voice.approval_answer(window).await
    }

    fn stopped(&self) {
        self.voice.stopped_cue();
    }
}
