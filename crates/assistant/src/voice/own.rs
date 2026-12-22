//! The voice's side of hearing itself (`echo.rs` decides): every line marks
//! its start, its text and its real end in [`OwnVoice`](super::echo::OwnVoice),
//! the cues their end, and the hands-free loop asks
//! [`hears_itself`](Voice::hears_itself) and
//! [`own_guarded`](Voice::own_guarded).
//!
//! A wake detection during a guarded line ([`Voice::own_wake`]) is never a
//! barge-in: no cue, no command, nothing sent. So that a spoken stop still
//! works over it, the moment is checked by local whisper (as the wake word
//! check, never the cloud), with [`STOP_LISTEN`] more of what follows; a stop
//! said over the line ([`echo::spoken_stop`]) stops it the Stop key's way.
//! Without a local whisper only the Stop key stops a guarded line.

use super::{Voice, echo};
use cc_core::traits::AudioClip;
use cc_core::workers::Coordinator;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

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

    /// Whether a wake detection now is our own word (`echo::OwnVoice::guarded`).
    pub(super) fn own_guarded(&self) -> bool {
        self.own.lock().unwrap().guarded(Instant::now())
    }

    /// A line starts playing (it holds the speech queue).
    pub(super) fn line_began(&self) {
        self.own.lock().unwrap().began();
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
    }

    /// A cue's sound ends at `until`.
    pub(super) fn cue_sounds_until(&self, until: Instant) {
        self.own.lock().unwrap().cue(until);
    }

    /// The detector fired during a guarded line (`heard`: the moment it
    /// fired): see the module docs. Never a barge-in; a stop said over the
    /// line stops it. What queued meanwhile is dropped: it was captured
    /// while our line played.
    pub(super) async fn own_wake(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        heard: AudioClip,
        coordinator: &Coordinator,
    ) {
        tracing::info!("hands-free: the wake word in our own line; not a barge-in");
        if let Some(verifier) = &self.verifier {
            let mut samples = heard.samples;
            let until = tokio::time::Instant::now() + STOP_LISTEN;
            while let Ok(Some(chunk)) = tokio::time::timeout_at(until, rx.recv()).await {
                samples.extend(chunk);
            }
            let clip = AudioClip {
                samples,
                sample_rate: heard.sample_rate,
            };
            let said = match verifier.transcribe(&clip).await {
                Ok(text) => text,
                Err(e) => {
                    tracing::debug!("hands-free: the stop check failed ({e})");
                    String::new()
                }
            };
            let line = self
                .own
                .lock()
                .unwrap()
                .guarded_line()
                .unwrap_or_default()
                .to_string();
            // Overheard words (ours or his): only at DEBUG.
            tracing::debug!("hands-free: over our own line, heard {:?}", said.trim());
            if echo::spoken_stop(&said, &line) {
                tracing::info!("hands-free: he said stop over our own line; stopping");
                coordinator.stop_foreground();
                self.stop();
            }
        }
        while rx.try_recv().is_ok() {}
    }
}
