//! The voice's half of spoken approvals (`approve::VoiceHearing` calls these):
//! saying a question through the speech queue and knowing it played to the end,
//! listening for one answer on the shared `MicHub`, and the stopped cue.
//!
//! Sharing the microphone: the question listens on its own `MicHub`
//! subscription. While it listens, the approval
//! [`Floor`](crate::approve::Floor) is open and the hands-free loop
//! (`listen.rs`) only resets its wake detector: no wake word, no follow-up,
//! nothing submitted. A wake word + "stop" then is heard by the question itself
//! (`interpret` gives Stop). While the question plays the floor is not open:
//! the wake word cuts it off as it cuts off any reply.

use super::hush::Hush;
use super::{Tone, Voice};
use crate::VoiceState;
use crate::approve::{Heard, Played, listen_on};
use cc_core::config::VoiceMode;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Longest answer recorded: answers are a few words.
const ANSWER_MAX_MS: u32 = 10_000;

/// How long the stopped cue waits, so the Stop key's path (which clears the
/// speaker) has run first.
const STOPPED_CUE_DELAY: Duration = Duration::from_millis(250);

/// Stops asked for within this long are one stop (one tone).
const STOPPED_ONCE: Duration = Duration::from_secs(2);

/// Puts the voice state back to rest when listening ends or is dropped.
struct AtRest<'a>(&'a Voice);

impl Drop for AtRest<'_> {
    fn drop(&mut self) {
        self.0.state(self.0.rest_state());
    }
}

/// Stops a question still playing when it is no longer wanted (under `both`
/// the card answered first and the question's future was dropped): its own
/// audio only. A question still waiting its turn is just dropped: the line
/// playing then belongs to something else.
struct HushOnDrop<'a>(&'a Voice, Hush, bool);

impl Drop for HushOnDrop<'_> {
    fn drop(&mut self) {
        if self.2 {
            self.1.silence();
            if self.1.is_playing()
                && let Some(s) = &self.0.speaker
            {
                s.interrupt();
            }
        }
    }
}

impl Voice {
    /// Say `line` after anything already queued: [`Played::Whole`] once it
    /// has played completely to the very end; [`Played::Cut`] when the user
    /// cut it off (the wake word, the mic button, the Stop key bump the speech
    /// generation); [`Played::Unplayed`] when it could not be played (voice
    /// off, no speaker, a live session, synthesis failed on any part of it).
    /// Spoken even with `voice.speak_replies` off: the user chose to answer by
    /// voice.
    pub(crate) async fn ask_aloud(&self, line: &str) -> Played {
        if self.cfg.voice.mode == VoiceMode::Off || line.trim().is_empty() {
            return Played::Unplayed;
        }
        // Heard like any line: it restarts the "still working" wait.
        self.heard_line(line);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = tx.send(line.to_string());
        drop(tx);
        let generation = self.speech.load(Ordering::SeqCst);
        let mut hush = HushOnDrop(self, Hush::new(), true);
        let line = hush.1.clone();
        let played = self
            .play_lines(rx, false, generation, None, true, Some(&line))
            .await;
        hush.2 = false;
        if played {
            Played::Whole
        } else if self.speech.load(Ordering::SeqCst) != generation {
            Played::Cut
        } else {
            Played::Unplayed
        }
    }

    /// Play the `waiting` tone, then listen without the wake word for one
    /// answer that starts within `window`, once the tone has finished plus
    /// `window::GUARD` (`approve::listen_on`, where the order is tested).
    pub(crate) async fn approval_answer(&self, window: Duration) -> Heard {
        let hub = match self.hub() {
            Ok(h) => h,
            Err(e) => return Heard::Failed(e.to_string()),
        };
        // Subscribed before the tone, so its echo is in the queue to be dropped.
        let mut rx = hub.subscribe();
        *self.follow_up_until.lock().unwrap() = None;
        let _rest = AtRest(self);
        self.state(VoiceState::Listening);
        self.chime(Tone::Waiting);
        let tone = async {
            if let Some(s) = &self.speaker {
                s.wait().await;
            }
        };
        let mut vad = self.vad_config();
        vad.max_ms = vad.max_ms.min(ANSWER_MAX_MS);
        let transcribe = |clip| async move {
            self.state(VoiceState::Thinking);
            self.stt.transcribe(&clip).await.map_err(|e| e.to_string())
        };
        listen_on(
            &mut rx,
            tone,
            vad,
            window,
            || self.is_speaking(),
            transcribe,
        )
        .await
    }

    /// The Stop key took effect: the `stopped` cue with `voice.state_cues`
    /// (new with the eyes-free profile; a spoken "stop" always had it).
    pub(crate) fn stop_key_cue(self: &Arc<Self>) {
        if self.cfg.voice.state_cues {
            self.stopped_cue();
        }
    }

    /// The `stopped` cue, just after the Stop key's path has cleared the speaker.
    /// Once per stop: a spoken "stop" to a question plays it here and then
    /// stops the turn the Stop key's way, which asks again.
    pub(crate) fn stopped_cue(self: &Arc<Self>) {
        {
            let mut last = self.last_stopped.lock().unwrap();
            if last.is_some_and(|t| t.elapsed() < STOPPED_ONCE) {
                return;
            }
            *last = Some(std::time::Instant::now());
        }
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(STOPPED_CUE_DELAY).await;
            me.chime(Tone::Stopped);
        });
    }
}
