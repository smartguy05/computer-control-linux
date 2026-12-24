//! The voice's side of hearing itself (`echo.rs` decides): every line marks
//! its start, its text and its real end in [`OwnVoice`](super::echo::OwnVoice),
//! the cues their end, and the hands-free loop asks
//! [`hears_itself`](Voice::hears_itself) and
//! [`own_guarded`](Voice::own_guarded).
//!
//! A wake detection during a guarded line is never a barge-in: no cue, no
//! command, nothing sent. So that a spoken stop still works over it, the
//! moment and [`STOP_LISTEN`] more of what follows ([`StopCheck`]) are
//! checked by local whisper (as the wake word check, never the cloud)
//! **while the hands-free loop goes on** feeding every chunk to the wake
//! word detector and the gate: nothing is dropped, so his own "Juniper, …"
//! said while the check transcribes is still heard. A stop said over the
//! line ([`echo::spoken_stop`]) stops it the Stop key's way
//! ([`Voice::stop_check`]). Without a local whisper only the Stop key stops
//! a guarded line.

use super::{Voice, echo};
use cc_core::traits::AudioClip;
use cc_core::workers::Coordinator;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// How much is heard after the detection for a spoken stop: "stop" or
/// "never mind" just after the name, said over our line.
pub(super) const STOP_LISTEN: Duration = Duration::from_millis(1500);

impl Voice {
    /// Whether the microphone may hear our own sound now: a line or cue
    /// plays, or its echo still rings (`echo::ECHO_TAIL` after the speaker's
    /// last sound).
    pub(super) fn hears_itself(&self) -> bool {
        if self.is_speaking() {
            return true;
        }
        let speaker = self.speaker.as_ref().and_then(|s| s.sounding_until());
        self.own
            .lock()
            .unwrap()
            .hears_itself(Instant::now(), speaker)
    }

    /// When our own sound ends: now while a line or cue plays (it goes on),
    /// else when the last one left the speaker (now if none ever played).
    pub(super) fn own_sound_end(&self) -> Instant {
        let now = Instant::now();
        let speaker = self.speaker.as_ref().and_then(|s| s.sounding_until());
        if self.is_speaking() {
            return speaker.map_or(now, |u| u.max(now));
        }
        self.own.lock().unwrap().sound_end(now, speaker)
    }

    /// Whether the microphone may have heard our own sound at `at`, a
    /// moment in the past (`echo::OwnVoice::heard_at`): a frame of a backlog
    /// is judged for when it was captured, not for now.
    pub(super) fn heard_itself_at(&self, at: Instant) -> bool {
        let speaker = self.speaker.as_ref().and_then(|s| s.sounding_until());
        let own = self.own.lock().unwrap();
        // Talking with no line marked yet: our sound, from when unknown.
        own.heard_at(at, speaker) || (self.talking.load(Ordering::SeqCst) && !own.playing())
    }

    /// Whether a wake detection now is our own word (`echo::OwnVoice::guarded`).
    pub(super) fn own_guarded(&self) -> bool {
        self.own.lock().unwrap().guarded(Instant::now())
    }

    /// A line starts playing (it holds the speech queue).
    pub(super) fn line_began(&self) {
        self.own.lock().unwrap().began_at(Instant::now());
    }

    /// More of the playing line's text, before it is synthesized.
    pub(super) fn line_text(&self, piece: &str) {
        self.own.lock().unwrap().text(piece);
    }

    /// The playing line is over (played, cut off or dropped): its sound
    /// ends when the speaker says.
    pub(super) fn line_ended(&self) {
        let now = Instant::now();
        let end = self
            .speaker
            .as_ref()
            .and_then(|s| s.sounding_until())
            .map_or(now, |u| u.max(now));
        self.own.lock().unwrap().ended(end);
        self.line_is_over();
    }

    /// A cue's sound ends at `until`.
    pub(super) fn cue_sounds_until(&self, until: Instant) {
        self.own.lock().unwrap().cue_from(Instant::now(), until);
    }

    /// Whether a stop can be checked for over our own line (a local
    /// whisper is set up).
    pub(super) fn checks_stops(&self) -> bool {
        self.verifier.is_some()
    }

    /// Whether `clip` (a wake detection during a guarded line and
    /// [`STOP_LISTEN`] after it) is him saying stop over the line: then the
    /// line and the turn stop, as the Stop key stops them.
    pub(super) async fn stop_check(&self, clip: AudioClip, coordinator: &Coordinator) {
        let Some(verifier) = &self.verifier else {
            return;
        };
        let said = match verifier.transcribe(&clip).await {
            Ok(text) => text,
            Err(e) => {
                tracing::debug!("hands-free: the stop check failed ({e})");
                return;
            }
        };
        let (line, phrase) = {
            let own = self.own.lock().unwrap();
            let line = own.guarded_line().unwrap_or_default().to_string();
            (line, own.phrase().unwrap_or_default().to_string())
        };
        // Overheard words (ours or his): only at DEBUG.
        tracing::debug!("hands-free: over our own line, heard {:?}", said.trim());
        if echo::spoken_stop(&said, &line, &phrase) {
            tracing::info!("hands-free: he said stop over our own line; stopping");
            self.said_stop(coordinator);
        }
    }
}

/// What the stop check hears: the moment the detector fired during a
/// guarded line and [`STOP_LISTEN`] of the chunks after it. The chunks are
/// only copied: each still goes through the hands-free gate.
pub(super) struct StopCheck {
    clip: AudioClip,
    /// Samples it holds once it is complete.
    full: usize,
}

impl StopCheck {
    /// After a detection whose moment is `heard`.
    pub fn new(heard: AudioClip) -> Self {
        let more = heard.sample_rate as usize * STOP_LISTEN.as_millis() as usize / 1000;
        Self {
            full: heard.samples.len() + more,
            clip: heard,
        }
    }

    /// A copy of the next chunk; the clip to check once [`STOP_LISTEN`]
    /// was heard.
    pub fn push(&mut self, chunk: &[i16]) -> Option<AudioClip> {
        self.clip.samples.extend_from_slice(chunk);
        (self.clip.samples.len() >= self.full).then(|| std::mem::take(&mut self.clip))
    }
}
