//! The assistant's own voice in the microphone. On speakers, with no echo
//! cancellation (Linux, Windows 10, most of the people this is for), every
//! line and cue reaches the microphone at full strength, and the room still
//! rings for a moment after the speaker's last sound ([`ECHO_TAIL`]).
//!
//! - [`OwnVoice`] keeps when our own sound plays: each line from its start to
//!   its real end (the speaker's own signal, not when it was queued) and each
//!   cue. While it [hears itself](OwnVoice::hears_itself) no speech is a
//!   follow-up, a carry-on or a pause he went on after.
//! - A line that [names the wake word](names_wake) (the greeting, the idle
//!   reminder, help or a reply that says it) is [guarded](OwnVoice::guarded)
//!   while it plays and for the tail: a wake detection then is our own word,
//!   never a barge-in. Only a stop said over it counts ([`spoken_stop`]); the
//!   Stop key always works. Lines that do not say it keep today's barge-in.
//! - [`startup_line`]: whether the operating system cancels the echo
//!   (`MicHub::os_echo_cancel_for(output_device)`; always false on Linux),
//!   logged once. Nothing else depends on it yet.
//!
//! Pure: instants are passed in.

use super::gate;
use cc_core::action::risk::Risk;
use cc_core::session::{Answer, interpret};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// After our own sound has really left the speaker, how long the microphone
/// may still hear it: the room's reverberation above the voice detector's
/// level (a living room's decays in about 0.3 s), the microphone's own
/// buffering (a 20 ms chunk plus 10-40 ms of capture latency), and the wake
/// word detector's decision a few frames after the word. Paid only by speech
/// starting this soon after a line; kept as short as that allows.
pub const ECHO_TAIL: Duration = Duration::from_millis(400);

/// Whether `text` names the wake phrase: says it, or a spelling one letter
/// off ([`gate::says_phrase`]). Strict on purpose: a guarded line can no
/// longer be cut off by his wake word, so an ordinary reply that says
/// "completed" or reads mail from "Janice" must not be guarded. (The wake
/// check's own tolerance, [`gate::heard_phrase`], only confirms a detection
/// the detector already made.)
pub fn names_wake(text: &str, phrase: &str) -> bool {
    gate::says_phrase(text, phrase)
}

/// How many words after the name a stop must come in ("Juniper, stop",
/// "Juniper, never mind", "Juniper, please stop").
const STOP_AFTER_NAME: usize = 2;

/// Whether `heard` (what whisper heard after a wake detection during a
/// guarded line) is him saying stop over `line`, as the approvals take a
/// stop ("stop", "cancel", "never mind", …): just after the name
/// (`phrase`), unless the line itself says a stop just after it; or
/// anywhere, when the line says no stop word at all. An echo of the line
/// says what the line says, so neither can be its echo.
pub fn spoken_stop(heard: &str, line: &str, phrase: &str) -> bool {
    let is_stop = |t: &str| interpret(t, Risk::Normal) == Answer::Stop;
    let named_stop = |t: &str| {
        gate::after_names(t, phrase, STOP_AFTER_NAME)
            .iter()
            .any(|w| is_stop(w))
    };
    (named_stop(heard) && !named_stop(line)) || (is_stop(heard) && !is_stop(line))
}

/// When our own voice and cues play (see the module docs).
#[derive(Debug, Default)]
pub struct OwnVoice {
    phrase: Option<String>,
    /// The line playing now.
    line: Option<Line>,
    /// The last line that named the wake word: its words, and when its
    /// guard ends.
    named: Option<(String, Instant)>,
    /// When our last sound (a line or a cue) leaves the speaker.
    sound_until: Option<Instant>,
    /// Our latest sounds, from their start (`None`: not known, so from
    /// ever) to their end, for [`heard_at`](Self::heard_at); at most
    /// [`KEPT_SOUNDS`].
    sounds: VecDeque<(Option<Instant>, Instant)>,
}

/// How many of our latest sounds are kept for [`OwnVoice::heard_at`]: a
/// backlog is seconds old, never minutes.
const KEPT_SOUNDS: usize = 16;

#[derive(Debug, Default)]
struct Line {
    text: String,
    names: bool,
    /// When it began (`None`: not known).
    start: Option<Instant>,
}

impl OwnVoice {
    /// For the enrolled wake `phrase` (none: no line is guarded).
    pub fn new(phrase: Option<&str>) -> Self {
        Self {
            phrase: phrase
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(String::from),
            ..Self::default()
        }
    }

    /// A line starts (it holds the speech queue), when it is not known.
    pub fn began(&mut self) {
        self.line = Some(Line::default());
    }

    /// A line starts at `at`.
    pub fn began_at(&mut self, at: Instant) {
        self.line = Some(Line {
            start: Some(at),
            ..Line::default()
        });
    }

    /// More of the playing line's text, before its audio is made.
    pub fn text(&mut self, piece: &str) {
        let Some(line) = &mut self.line else { return };
        line.text.push_str(piece);
        if !line.names
            && let Some(phrase) = &self.phrase
        {
            line.names = names_wake(&line.text, phrase);
        }
    }

    /// The line is over; its last sound leaves the speaker at `sound_until`.
    pub fn ended(&mut self, sound_until: Instant) {
        let Some(line) = self.line.take() else {
            return self.cue(sound_until);
        };
        if line.names {
            let until = sound_until + ECHO_TAIL;
            let later = self.named.as_ref().is_none_or(|(_, u)| until > *u);
            if later {
                self.named = Some((line.text, until));
            }
        }
        self.sounded(line.start, sound_until);
    }

    /// A cue's sound leaves the speaker at `until` (when it began is not
    /// known).
    pub fn cue(&mut self, until: Instant) {
        self.sounded(None, until);
    }

    /// A cue sounds from `from` until `until`.
    pub fn cue_from(&mut self, from: Instant, until: Instant) {
        self.sounded(Some(from), until);
    }

    fn sounded(&mut self, from: Option<Instant>, until: Instant) {
        self.sound_until = Some(self.sound_until.map_or(until, |u| u.max(until)));
        self.sounds.push_back((from, until));
        while self.sounds.len() > KEPT_SOUNDS {
            self.sounds.pop_front();
        }
    }

    /// Whether the microphone may have heard our own sound at `at` (a
    /// moment in the past: a backlog's frame): a line playing had begun by
    /// then, or one of our sounds played then or rang on less than
    /// [`ECHO_TAIL`] after it (the last one's end is also `speaker_until`,
    /// the speaker's own signal, when that is later).
    pub fn heard_at(&self, at: Instant, speaker_until: Option<Instant>) -> bool {
        if let Some(line) = &self.line {
            if line.start.is_none_or(|s| s <= at) {
                return true;
            }
        } else if let (Some(until), Some((from, _))) = (speaker_until, self.sounds.back())
            && from.is_none_or(|s| s <= at)
            && at < until + ECHO_TAIL
        {
            return true;
        }
        self.sounds
            .iter()
            .any(|(from, until)| from.is_none_or(|s| s <= at) && at < *until + ECHO_TAIL)
    }

    /// Whether a line is playing (marked as begun and not ended).
    pub fn playing(&self) -> bool {
        self.line.is_some()
    }

    /// Whether the microphone may hear our own sound at `now`: a line is
    /// playing, or our last sound (also `speaker_until`, the speaker's own
    /// signal) ended less than [`ECHO_TAIL`] ago.
    pub fn hears_itself(&self, now: Instant, speaker_until: Option<Instant>) -> bool {
        if self.line.is_some() {
            return true;
        }
        let end = match (self.sound_until, speaker_until) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        end.is_some_and(|e| now < e + ECHO_TAIL)
    }

    /// When our own sound ends, seen at `now`: now while a line plays,
    /// else the later of our last sound's end and `speaker_until` (the
    /// speaker's own signal); `now` when nothing ever played.
    pub fn sound_end(&self, now: Instant, speaker_until: Option<Instant>) -> Instant {
        if self.line.is_some() {
            return speaker_until.map_or(now, |u| u.max(now));
        }
        match (self.sound_until, speaker_until) {
            (Some(a), Some(b)) => a.max(b),
            (a, b) => a.or(b).unwrap_or(now),
        }
    }

    /// Whether a wake detection at `now` is our own word: a line naming it
    /// plays, or one ended less than [`ECHO_TAIL`] ago.
    pub fn guarded(&self, now: Instant) -> bool {
        self.line.as_ref().is_some_and(|l| l.names)
            || self.named.as_ref().is_some_and(|(_, until)| now < *until)
    }

    /// The enrolled wake phrase, if any.
    pub fn phrase(&self) -> Option<&str> {
        self.phrase.as_deref()
    }

    /// The words of the line that named the wake word (the one playing, else
    /// the last), for [`spoken_stop`].
    pub fn guarded_line(&self) -> Option<&str> {
        match &self.line {
            Some(l) if l.names => Some(&l.text),
            _ => self.named.as_ref().map(|(t, _)| t.as_str()),
        }
    }
}

/// The start-up log line for whether the OS cancels echo for `output_device`
/// (empty = the default speaker).
pub fn startup_line(os_echo_cancel: bool, output_device: &str) -> String {
    let device = output_device.trim();
    let speaker = if device.is_empty() {
        "the default speaker".to_string()
    } else {
        format!("\"{device}\"")
    };
    if os_echo_cancel {
        format!("The system's echo cancellation is on for {speaker}.")
    } else {
        format!(
            "The system has no echo cancellation for {speaker}: \
             the assistant's own voice may reach the microphone."
        )
    }
}

#[cfg(test)]
#[path = "echo_tests.rs"]
mod tests;
