//! Taking spoken commands: on the Talk button, or hands-free after the wake word.

use super::cue::PauseCue;
use super::ears::Ears;
use super::gate::{self, Decision};
use super::{Task, Tone, Voice};
use crate::{UiEvent, VoiceState};
use cc_audio::wake::{WakeDetector, enroll};
use cc_audio::{MicHub, VadConfig, VadEvent, record_utterance_with};
use cc_core::config::VoiceMode;
use cc_core::traits::{AudioClip, ChatModel};
use cc_core::workers::Coordinator;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Longest a command waits, from the detection, for the wake word double
/// check's verdict before it is submitted anyway (fails open, as a failed check
/// does).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const WAKE_CHECK_TIMEOUT: Duration = Duration::from_millis(2500);

impl Voice {
    pub(super) fn vad_config(&self) -> VadConfig {
        VadConfig {
            silence_ms: self.cfg.voice.silence_ms,
            long_silence_ms: self.cfg.voice.long_pause_ms,
            max_ms: self.cfg.voice.max_command_secs.saturating_mul(1000),
            ..VadConfig::default()
        }
    }

    /// Talk button: record one command and submit it.
    pub(super) async fn listen_once(&self, coordinator: Arc<Coordinator>) {
        let mut rx = match self.hub() {
            Ok(hub) => hub.subscribe(),
            Err(e) => {
                self.notice(e.to_string());
                return;
            }
        };
        // Talk button or key: a soft tock says it is listening, so the user need not
        // look at the pill. It is quiet and short; whisper ignores it.
        self.chime(Tone::Listening);
        self.command(
            &mut rx,
            Vec::new(),
            Duration::from_secs(8),
            None,
            false,
            &coordinator,
        )
        .await;
    }

    /// Record until the user stops talking, transcribe locally, submit.
    /// With `wake`, the wake phrase is removed from the start of the transcript, and
    /// if nothing is left (the user said only the name and paused) it listens again.
    /// With `cue`, a soft tock plays if the user pauses after the wake word (never
    /// when they say the command in one breath; see `cue.rs`).
    /// Returns whether a command was submitted.
    async fn command(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        wait: Duration,
        wake: Option<&str>,
        cue: bool,
        coordinator: &Coordinator,
    ) -> bool {
        let mut prefix = Some(prefix);
        let attempts = if wake.is_some() { 2 } else { 1 };
        let vad = self.vad_config();
        let mut pause = cue.then(|| PauseCue::new(vad.sample_rate));
        for _ in 0..attempts {
            self.state(VoiceState::Listening);
            let result = async {
                let on_frame = |f: &[i16], e: VadEvent| {
                    if pause.as_mut().is_some_and(|p| p.push(f, e)) {
                        self.chime(Tone::Listening);
                    }
                };
                let mut clip = record_utterance_with(rx, vad, wait, on_frame).await?;
                let speech_end = Instant::now();
                if let Some(mut samples) = prefix.take().filter(|p| !p.is_empty()) {
                    samples.extend(clip.samples);
                    clip = AudioClip {
                        samples,
                        sample_rate: clip.sample_rate,
                    };
                }
                let text = self.hear(rx, clip).await;
                tracing::info!(
                    "voice timing: speech end to transcript {} ms",
                    speech_end.elapsed().as_millis()
                );
                text
            }
            .await;
            self.state(self.rest_state());
            let text = match result {
                Ok(t) => match wake {
                    Some(phrase) => gate::strip_wake(&t, phrase),
                    None => t,
                },
                Err(e) => {
                    self.notice(e.to_string());
                    return false;
                }
            };
            if !gate::is_noise(&text) {
                // The end of what they said was accepted.
                self.chime(Tone::Heard);
                self.last_exchange.lock().unwrap().0 = text.clone();
                let _ = self.ui.send(UiEvent::UserSaid(text.clone())).await;
                coordinator.submit(&text);
                return true;
            }
        }
        self.notice("I didn't catch that.");
        if let Some(f) = self.on_not_caught.get() {
            f();
        }
        false
    }

    /// Second check on a detection: does whisper hear the phrase in that moment? The
    /// acoustic detector alone also fires on look-alikes ("paper", "June"). Fails
    /// open if whisper itself fails, so hands-free never silently stops working.
    async fn wake_confirmed(&self, heard: &AudioClip, phrase: &str, score: f32) -> bool {
        let Some(verifier) = &self.verifier else {
            return true;
        };
        if gate::confident(score, self.cfg.voice.wake_threshold) {
            return true;
        }
        let started = Instant::now();
        let checked = verifier.transcribe(heard).await;
        tracing::info!(
            "voice timing: wake word check {} ms",
            started.elapsed().as_millis()
        );
        match checked {
            Ok(t) if gate::heard_phrase(&t, phrase) => true,
            Ok(t) => {
                tracing::info!(
                    "hands-free: ignored a look-alike (score {score:.2}, {:?})",
                    t.trim()
                );
                false
            }
            Err(e) => {
                tracing::warn!("wake word check failed ({e}); accepting the detection");
                true
            }
        }
    }

    /// After a wake word detection scoring `score`: start listening at once
    /// (warming the connections), record and transcribe the command while the
    /// double check (`wake_confirmed`) runs beside it, and submit it unless the
    /// check rejected it first; a check still running waits at most until
    /// [`WAKE_CHECK_TIMEOUT`] after the detection. A rejected command is
    /// dropped silently. Returns whether a command was submitted.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) async fn wake_command(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        heard: AudioClip,
        phrase: &str,
        score: f32,
        coordinator: &Coordinator,
    ) -> bool {
        let _ = (rx, prefix, heard, phrase, score, coordinator);
        todo!("Voice::wake_command")
    }

    /// Start listening for the wake word, if it is turned on and set up. `model`
    /// judges whether speech in the follow-up window was meant for the assistant.
    pub fn start_hands_free(
        self: &Arc<Self>,
        coordinator: Arc<Coordinator>,
        model: Arc<dyn ChatModel>,
    ) {
        if !self.cfg.voice.wake || self.cfg.voice.mode != VoiceMode::Pipeline {
            return;
        }
        let Some(path) = enroll::default_path().filter(|p| p.exists()) else {
            self.notice(format!(
                "Hands-free is on, but no wake word is set up yet: run `{}`.",
                cc_core::app::current().command("wakeword setup")
            ));
            return;
        };
        let detector = match WakeDetector::load(&path, self.cfg.voice.wake_threshold) {
            Ok(d) => d,
            Err(e) => {
                self.notice(e.to_string());
                return;
            }
        };
        let hub = match self.hub() {
            Ok(h) => h,
            Err(e) => {
                self.notice(format!("Hands-free needs a microphone: {e}"));
                return;
            }
        };
        let me = self.clone();
        let handle =
            tokio::spawn(async move { me.hands_free(detector, hub, coordinator, model).await });
        *self.hands_free.lock().unwrap() = Some(handle);
        self.state(VoiceState::Armed);
    }

    pub(super) fn button_listening(&self) -> bool {
        matches!(&*self.task.lock().unwrap(),
            Task::Listening(h) | Task::Live(h) if !h.is_finished())
    }

    pub(super) fn in_follow_up(&self) -> bool {
        let mut until = self.follow_up_until.lock().unwrap();
        match *until {
            Some(t) if t > Instant::now() => true,
            Some(_) => {
                *until = None;
                false
            }
            None => false,
        }
    }

    async fn hands_free(
        &self,
        mut detector: WakeDetector,
        hub: MicHub,
        coordinator: Arc<Coordinator>,
        model: Arc<dyn ChatModel>,
    ) {
        let mut rx = hub.subscribe();
        let mut ears = Ears::new(self.vad_config());
        tracing::info!("hands-free: listening for the wake word");
        while let Some(chunk) = rx.recv().await {
            // Yields while the Talk button records or a spoken approval listens
            // (its answer is never also a wake word, a follow-up or a command).
            let (decision, score) = self.gate(&mut ears, &mut detector, &chunk);
            match decision {
                Decision::Nothing => continue,
                Decision::Wake => {
                    let phrase = detector.phrase().to_string();
                    let prefix = ears.prefix();
                    let heard = ears.heard();
                    // Audio keeps queueing in `rx` meanwhile, so nothing said is lost.
                    let score = score.unwrap_or_default();
                    if !self.wake_confirmed(&heard, &phrase, score).await {
                        detector.reset();
                        ears.forget();
                        continue;
                    }
                    tracing::info!("hands-free: wake word (score {score:.2})");
                    self.interrupt_speech();
                    *self.follow_up_until.lock().unwrap() = None;
                    // Keep every sample from here on, so "Juniper, open my email" works in
                    // one breath. The pill shows Listening at once; the tock plays only
                    // if they pause (it plays over the recording, where whisper hears a
                    // tone, not words).
                    if !self
                        .command(
                            &mut rx,
                            prefix,
                            Duration::from_secs(6),
                            Some(&phrase),
                            true,
                            &coordinator,
                        )
                        .await
                    {
                        self.chime(Tone::Done);
                    }
                }
                Decision::FollowUp => {
                    // The window stays open while this is judged; `follow_up` closes
                    // it only if the speech was meant for us.
                    let prefix = ears.prefix();
                    self.follow_up(&mut rx, prefix, &coordinator, model.as_ref())
                        .await;
                }
            }
            detector.reset();
            ears.restart(self.in_follow_up());
        }
    }
}

#[cfg(test)]
#[path = "wake_tests.rs"]
mod wake_tests;
