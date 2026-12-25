//! What the voice makes heard, told to the session's [`Sounds`] (see
//! `sound.rs`): the state tones through [`Voice::chime`], and each spoken line
//! as it is handed to the speech queue.

use super::{Sound, Sounds, Tone, Voice};
use cc_audio::tones;
use cc_core::config::VoiceMode;
use cc_core::traits::AudioClip;
use std::sync::Arc;

/// The sound for each state.
fn clip(tone: Tone) -> AudioClip {
    match tone {
        Tone::Listening => tones::listening(),
        Tone::Heard => tones::heard(),
        Tone::Working => tones::working(),
        Tone::Waiting => tones::waiting(),
        Tone::Done => tones::done(),
        Tone::Failed => tones::failed(),
        Tone::Stopped => tones::stopped(),
    }
}

impl Voice {
    /// Hear what the voice makes heard (`Parts::sounds`). Set once.
    pub fn set_sounds(&self, sounds: Arc<dyn Sounds>) {
        let _ = self.sounds.set(sounds);
    }

    /// A state tone at `voice.cue_volume`. None at all with `voice.cues`
    /// off or a volume of 0 (the pill still shows the state), and the ones
    /// that [tell the state](Tone::tells_state) only with `voice.state_cues`.
    pub(crate) fn chime(&self, tone: Tone) {
        let volume = self.cfg.voice.cue_volume;
        if !self.cfg.voice.cues || volume <= 0.0 || self.cfg.voice.mode == VoiceMode::Off {
            return;
        }
        if tone.tells_state() && !self.cfg.voice.state_cues {
            return;
        }
        self.touch();
        if let Some(sounds) = self.sounds.get() {
            sounds.heard(Sound::Tone(tone));
        }
        if let Some(s) = &self.speaker {
            let sound = clip(tone);
            // The tone and its echo in the microphone are not him going on
            // (`carry_on.rs`); the echo tail also covers one queued tone.
            let length = std::time::Duration::from_secs_f32(sound.seconds());
            let ends = std::time::Instant::now() + length;
            self.carry
                .lock()
                .unwrap()
                .cue_until(ends + super::ears::ECHO_TAIL);
            // Until the speaker's own signal takes over (`own.rs`).
            self.cue_sounds_until(ends);
            s.play(&tones::scaled(sound, volume));
        }
    }

    /// Whether spoken lines are made heard at all (a speaker aside).
    pub(crate) fn says_lines(&self) -> bool {
        self.cfg.voice.speak_replies && self.cfg.voice.mode != VoiceMode::Off
    }

    /// `text` is handed to the speech queue: tell the session's sounds, and
    /// restart the "still working" wait.
    pub(super) fn line_said(&self, text: &str) {
        if !self.says_lines() {
            return;
        }
        self.line_is_over();
        self.heard_line(text);
    }

    /// [`line_said`](Self::line_said) whatever `voice.speak_replies` says: a
    /// spoken question is asked aloud even with replies only shown.
    pub(super) fn heard_line(&self, text: &str) {
        if text.trim().is_empty() || self.cfg.voice.mode == VoiceMode::Off || self.live_active() {
            return;
        }
        *self.last_line.lock().unwrap() = Some(tokio::time::Instant::now());
        self.touch();
        if let Some(sounds) = self.sounds.get() {
            sounds.heard(Sound::Line(text.to_string()));
        }
    }

    /// Something was said, heard or done now (the idle reminder's clock).
    pub(crate) fn touch(&self) {
        *self.activity.lock().unwrap() = tokio::time::Instant::now();
    }

    /// When a line was last handed to the voice.
    pub(super) fn last_line_at(&self) -> Option<tokio::time::Instant> {
        *self.last_line.lock().unwrap()
    }

    /// Whether the OS cancels echo for the speaker in use (`None` until the
    /// microphone has been opened; always false on Linux). Nothing depends on
    /// it yet: every listening path assumes it does not (`echo.rs`).
    pub fn os_echo_cancel(&self) -> Option<bool> {
        self.echo_cancel.get().copied()
    }
}
