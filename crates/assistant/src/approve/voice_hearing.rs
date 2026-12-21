//! [`VoiceHearing`]: the real [`Hearing`], over the session's `Voice`.
//!
//! - `say` goes through the voice's speech queue (`Voice::speak_from`, so it
//!   never talks over narration or a reply) and returns once the speaker has
//!   finished playing; false when nothing could be played.
//! - `listen` subscribes to the shared `MicHub`, plays the `waiting` tone, waits
//!   for it to finish, then [`window::discard_until`](super::window::discard_until)
//!   playback end + 300 ms, records one utterance whose speech starts after that
//!   ([`window::Onset`](super::window::Onset) over the VAD) within the window,
//!   and transcribes it (`Voice::hear`). The raw transcript is returned.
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
        let _ = (&self.voice, line);
        todo!("VoiceHearing::say")
    }

    async fn listen(&self, window: Duration) -> Heard {
        let _ = window;
        todo!("VoiceHearing::listen")
    }

    fn stopped(&self) {
        todo!("VoiceHearing::stopped")
    }
}
