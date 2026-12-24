//! Spoken replies (streamed, so the first words play while the rest is generated).

use super::Voice;
use super::hush::Hush;
use crate::VoiceState;
use cc_core::config::VoiceMode;
use cc_core::traits::ChatModel;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Sent at a line's first audio (a step waits for its announcement).
pub(crate) type Started = tokio::sync::oneshot::Sender<()>;

/// Clears `Voice::talking` when a line ends, however it ends, and marks its
/// end for the echo guard (`own.rs`).
struct Talking<'a>(&'a Voice);

impl Drop for Talking<'_> {
    fn drop(&mut self) {
        self.0.talking.store(false, Ordering::SeqCst);
        self.0.line_ended();
    }
}

impl Voice {
    /// Speak a reply (pipeline mode), then listen for a follow-up. Does nothing in
    /// live mode or without a speaker.
    pub async fn speak(&self, text: &str) {
        self.say(text, true).await;
    }

    /// Say something he must hear that is no reply: it opens no follow-up
    /// window and "say that again" does not repeat it.
    pub(crate) async fn inform(&self, text: &str) {
        self.say(text, false).await;
    }

    /// Say what is happening out of sight ("Searching the web…"). Same voice and
    /// queue as replies, but it does not open the follow-up window.
    pub async fn narrate(&self, text: &str) {
        self.narrate_cued(text, None).await;
    }

    /// [`narrate`](Self::narrate), sending on `started` at the line's first
    /// audio (dropped unsent if it never plays).
    pub(crate) async fn narrate_cued(&self, text: &str, started: Option<Started>) {
        if self.cfg.voice.narrate {
            self.say_cued(text, false, started).await;
        }
    }

    /// Announce an on-screen step ("Clicking Reply.", `voice.narrate_steps`):
    /// the same queue as replies, no follow-up window. `started` is sent at
    /// its first audio, so the step can wait for it (`narrate::cue`).
    pub(crate) async fn announce(&self, text: &str, started: Option<Started>) {
        self.say_cued(text, false, started).await;
    }

    /// Whether the voice is still saying something (announcements wait).
    pub(crate) fn is_busy(&self) -> bool {
        self.is_speaking()
    }

    /// Whether replies are spoken at all (the turn timing line waits for one).
    pub(crate) fn replies_spoken(&self) -> bool {
        self.speaks()
    }

    /// Whether replies are spoken at all.
    pub(super) fn speaks(&self) -> bool {
        self.speaker.is_some()
            && self.cfg.voice.speak_replies
            && self.cfg.voice.mode != VoiceMode::Off
    }

    pub(super) async fn say(&self, text: &str, follow_up: bool) {
        self.say_cued(text, follow_up, None).await;
    }

    async fn say_cued(&self, text: &str, follow_up: bool, started: Option<Started>) {
        if text.trim().is_empty() {
            return;
        }
        self.line_said(text);
        if follow_up {
            self.remember_reply(text);
        }
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = tx.send(text.to_string());
        drop(tx);
        // Read before queueing, so a stop also drops lines still waiting their turn.
        let generation = self.speech.load(Ordering::SeqCst);
        // "Still working on it." is no answer: never the turn's first audio.
        let timed = text.trim() != super::STILL_WORKING;
        self.speak_from(rx, follow_up, generation, started, timed)
            .await;
    }

    /// Say `text` as a reply that stops the moment `hush` is silenced, and
    /// never starts after it (`hush.rs`).
    pub(super) async fn say_hushed(&self, text: &str, hush: &Hush) {
        self.line_said(text);
        self.remember_reply(text);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = tx.send(text.to_string());
        drop(tx);
        let generation = self.speech.load(Ordering::SeqCst);
        if self.speaks() {
            self.play_lines(rx, true, generation, None, true, Some(hush))
                .await;
        }
    }

    /// Speak the text arriving on `text` (all at once, or as the model writes it).
    /// `generation` is the value of `speech` when the line was asked for.
    pub(super) async fn speak_from(
        &self,
        text: tokio::sync::mpsc::UnboundedReceiver<String>,
        follow_up: bool,
        generation: u64,
        started: Option<Started>,
        timed: bool,
    ) {
        if self.speaks() {
            self.play_from(text, follow_up, generation, started, timed)
                .await;
        }
    }

    /// [`speak_from`](Self::speak_from) whether or not replies are spoken; true
    /// when the whole line played to its end (not interrupted, something
    /// played, and the voice did not fail on any part of it). `first_audio`
    /// is sent as its first sound plays; with `timed`, that is also the
    /// turn's first audio on the turn clock.
    pub(super) async fn play_from(
        &self,
        text: tokio::sync::mpsc::UnboundedReceiver<String>,
        follow_up: bool,
        generation: u64,
        first_audio: Option<Started>,
        timed: bool,
    ) -> bool {
        self.play_lines(text, follow_up, generation, first_audio, timed, None)
            .await
    }

    /// [`play_from`](Self::play_from); with `hush`, the line also ends (or never
    /// starts) once it is silenced, and only its own audio is cleared.
    pub(super) async fn play_lines(
        &self,
        text: tokio::sync::mpsc::UnboundedReceiver<String>,
        follow_up: bool,
        generation: u64,
        first_audio: Option<Started>,
        timed: bool,
        hush: Option<&Hush>,
    ) -> bool {
        let mut first_audio = first_audio;
        let Some(speaker) = &self.speaker else {
            return false;
        };
        if self.live_active() {
            return false;
        }
        // Stop (button, Esc, wake word) bumps this; a reply that sees it change stops
        // playing at once and abandons its synthesis instead of draining it.
        let current = || {
            self.speech.load(Ordering::SeqCst) == generation && !hush.is_some_and(Hush::is_silenced)
        };
        // One line at a time: a narration finishes before the reply starts.
        let _turn = self.queue.lock().await;
        if !current() {
            return false;
        }
        // He is being heard: on speakers this line would be in his
        // recording, so it waits for him a while (`hold.rs`).
        self.hold_for_him(generation).await;
        if !current() {
            return false;
        }
        self.talking.store(true, Ordering::SeqCst);
        // It holds the queue: the speaker now has only this line's audio.
        // Not cleared if this future is dropped while it plays: whoever
        // dropped it then clears the speaker (`approval.rs`).
        if let Some(h) = hush {
            h.set_playing(true);
        }
        self.lines.fetch_add(1, Ordering::SeqCst);
        self.line_began();
        // Also when this future is dropped (a spoken question the card answered).
        let _talking = Talking(self);
        let asked = std::time::Instant::now();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let play = async {
            let mut started = false;
            while let Some(clip) = rx.recv().await {
                if !current() {
                    break;
                }
                if !started {
                    tracing::info!(
                        "voice timing: first audio {} ms after the line was ready to speak",
                        asked.elapsed().as_millis()
                    );
                    if timed {
                        self.clock.first_audio(std::time::Instant::now());
                    }
                    self.state(VoiceState::Speaking);
                    started = true;
                }
                let gain = self.gain();
                let clip = if gain == 1.0 {
                    clip
                } else {
                    // "Louder" / "quieter", within safe bounds (`adjust::GAIN_RANGE`).
                    cc_audio::tones::scaled(clip, gain)
                };
                speaker.play(&clip);
                if let Some(tx) = first_audio.take() {
                    let _ = tx.send(());
                }
            }
            started
        };
        let cancelled = || async {
            while current() {
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        };
        // Each piece is seen before it is synthesized: a line that names the
        // wake word is guarded before its audio plays (`echo.rs`).
        let synth =
            super::stream::synthesize(self.tts.as_ref(), text, tx, |piece| self.line_text(piece));
        let (heard, started) = tokio::select! {
            (heard, started) = async { tokio::join!(synth, play) } => {
                if started {
                    tokio::select! {
                        () = speaker.wait() => {}
                        () = cancelled() => {}
                    }
                }
                (heard, started)
            }
            () = cancelled() => (super::stream::Synthesized { text: String::new(), whole: false }, false),
        };
        self.talking.store(false, Ordering::SeqCst);
        if let Some(h) = hush {
            h.set_playing(false);
        }
        if hush.is_some_and(Hush::is_silenced) && self.speech.load(Ordering::SeqCst) == generation {
            // Answered while it played: its own audio stops now.
            speaker.interrupt();
        }
        if !current() {
            // Interrupted: whoever interrupted decides what happens next.
            return false;
        }
        if follow_up {
            self.last_exchange.lock().unwrap().1 = cc_audio::tts::speakable(&heard.text);
            self.open_follow_up();
        }
        if started {
            self.state(self.rest_state());
        }
        // A line the voice failed on part of the way was not heard whole.
        started && heard.whole
    }

    /// The hello at startup, naming the wake word. Written by `model` (a stock
    /// line if it is slow); it opens no follow-up window.
    pub async fn greet(&self, model: Arc<dyn ChatModel>) {
        if !self.cfg.voice.greet
            || !self.cfg.voice.speak_replies
            || self.cfg.voice.mode != VoiceMode::Pipeline
            || self.speaker.is_none()
        {
            return;
        }
        // Set only when hands-free is on, so the name is one it will hear.
        let phrase = self.wake_phrase.as_deref();
        let line = super::greet::line(model.as_ref(), phrase, Duration::from_secs(4)).await;
        // The greeting can name him: its words only at DEBUG.
        tracing::debug!("greeting: {line}");
        self.say(&line, false).await;
    }

    /// `<app> say --cue`: the listening tock, then the "didn't catch that" note.
    pub async fn preview_cues(&self) {
        let Some(speaker) = &self.speaker else { return };
        for tone in [super::Tone::Listening, super::Tone::Done] {
            self.chime(tone);
            speaker.wait().await;
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
    }

    /// Playing (until its last sound has left the speaker), or still
    /// generating a reply that will play.
    pub(super) fn is_speaking(&self) -> bool {
        self.talking.load(Ordering::SeqCst) || self.speaker.as_ref().is_some_and(|s| s.sounding())
    }

    /// Stop the current reply now, including the part not generated yet.
    pub(super) fn interrupt_speech(&self) {
        self.speech.fetch_add(1, Ordering::SeqCst);
        if let Some(s) = &self.speaker {
            s.interrupt();
        }
    }
}
