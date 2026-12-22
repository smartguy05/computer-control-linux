//! The voice's half of spoken adjustments (`adjust.rs` is the pure half):
//! "talk slower" changes the shared rate the engines read on their next line,
//! "louder" the gain on what is played, "say that again" repeats the last
//! reply. For this session only; the config file is never written.

use super::{Tuning, Voice, VoiceCommand};
use std::sync::Arc;

/// Said to "say that again" before anything was said.
const NOTHING_YET: &str = "I haven't said anything yet.";

impl Voice {
    /// The output gain on spoken replies ("louder", "quieter").
    pub(super) fn gain(&self) -> f32 {
        self.tuning.lock().unwrap().gain
    }

    /// `text` was the reply just given ("say that again" repeats it).
    pub(super) fn remember_reply(&self, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            *self.last_reply.lock().unwrap() = text.to_string();
        }
    }

    /// The session's note for later requests ("shorter answers"). Set once.
    pub fn set_request_note(&self, note: crate::note::RequestNote) {
        let _ = self.note.set(note);
    }

    /// Whether "talk slower", "say that again" and the other spoken
    /// adjustments are answered here: only with `voice.spoken_adjustments`
    /// (the eyes-free profile) and only where replies are spoken, so a typed
    /// or unspoken "louder" is never swallowed without an answer; it reaches
    /// the model, as it always did.
    pub(crate) fn takes_adjustments(&self) -> bool {
        self.cfg.voice.spoken_adjustments && self.says_lines() && !self.live_active()
    }

    /// Carry out a spoken adjustment now, and say so (or repeat the last reply)
    /// in a task of its own. Returns the session's tuning after it.
    pub(crate) fn adjust(self: &Arc<Self>, command: VoiceCommand) -> Tuning {
        let (line, tuning) = {
            let mut tuning = self.tuning.lock().unwrap();
            let line = tuning.apply(command);
            (line, tuning.clone())
        };
        self.rate.set(tuning.rate);
        if let Some(note) = self.note.get() {
            note.set(tuning.request_note());
        }
        tracing::info!(
            "spoken adjustment {command:?}: rate {:.2}, gain {:.2}, short {}",
            tuning.rate,
            tuning.gain,
            tuning.short
        );
        let me = self.clone();
        tokio::spawn(async move {
            match line {
                Some(line) => me.say(&line, false).await,
                None => {
                    let last = me.last_reply.lock().unwrap().clone();
                    if last.is_empty() {
                        me.say(NOTHING_YET, false).await;
                    } else {
                        me.say(&last, true).await;
                    }
                }
            }
        });
        tuning
    }
}
