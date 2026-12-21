//! Taking spoken commands: on the Talk button, or hands-free after the wake word.

use super::cue::PauseCue;
use super::gate::{self, Decision};
use super::{Task, Voice};
use crate::{UiEvent, VoiceState};
use cc_audio::wake::{WakeDetector, enroll};
use cc_audio::{MicHub, Vad, VadConfig, VadEvent, record_utterance_with, tones};
use cc_core::config::VoiceMode;
use cc_core::traits::{AudioClip, ChatModel};
use cc_core::workers::Coordinator;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Audio kept from just before the wake word fired or follow-up speech started. The
/// detector fires a moment after the phrase ends, so this holds the first words of
/// a command said in the same breath. Leftovers of the phrase are stripped later.
const PRE_ROLL_MS: usize = 800;
/// Audio checked by whisper when the detector fires: long enough to hold the whole
/// phrase plus the detector's delay.
const VERIFY_MS: usize = 1600;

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
        self.chime(tones::listening());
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
                        self.chime(tones::listening());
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
                self.last_exchange.lock().unwrap().0 = text.clone();
                let _ = self.ui.send(UiEvent::UserSaid(text.clone())).await;
                coordinator.submit(&text);
                return true;
            }
        }
        self.notice("I didn't catch that.");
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

    fn button_listening(&self) -> bool {
        matches!(&*self.task.lock().unwrap(),
            Task::Listening(h) | Task::Live(h) if !h.is_finished())
    }

    fn in_follow_up(&self) -> bool {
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
        let vad_cfg = self.vad_config();
        let frame = vad_cfg.sample_rate as usize / 50;
        let pre_roll = vad_cfg.sample_rate as usize * PRE_ROLL_MS / 1000;
        let mut vad = Vad::new(vad_cfg);
        let mut pending: Vec<i16> = Vec::new();
        let mut recent: VecDeque<i16> = VecDeque::with_capacity(pre_roll * 2);
        let verify_len = vad_cfg.sample_rate as usize * VERIFY_MS / 1000;
        let mut window: VecDeque<i16> = VecDeque::with_capacity(verify_len * 2);
        let mut was_following = false;
        tracing::info!("hands-free: listening for the wake word");
        while let Some(chunk) = rx.recv().await {
            // The Talk button records, or a spoken approval has the floor (its
            // answer is never also a wake word, a follow-up or a command).
            if self.button_listening() || self.floor.is_open() {
                detector.reset();
                pending.clear();
                vad = Vad::new(vad_cfg);
                was_following = false;
                continue;
            }
            let score = detector.push(&chunk);
            let wake_hit = score.is_some();
            let speaking = self.is_speaking();
            let in_follow_up = self.in_follow_up();
            if was_following && !in_follow_up && !speaking {
                // The window ran out with nothing for us: back to the wake word.
                self.state(self.rest_state());
            }
            was_following = in_follow_up;
            let mut speech_started = false;
            if in_follow_up && !speaking {
                pending.extend_from_slice(&chunk);
                while pending.len() >= frame {
                    let f: Vec<i16> = pending.drain(..frame).collect();
                    speech_started |= vad.push(&f) == VadEvent::SpeechStart;
                }
            } else {
                pending.clear();
                vad = Vad::new(vad_cfg);
            }
            recent.extend(chunk.iter().copied());
            while recent.len() > pre_roll {
                recent.pop_front();
            }
            window.extend(chunk.iter().copied());
            while window.len() > verify_len {
                window.pop_front();
            }
            match gate::decide(wake_hit, speech_started, speaking, in_follow_up) {
                Decision::Nothing => continue,
                Decision::Wake => {
                    let phrase = detector.phrase().to_string();
                    let prefix: Vec<i16> = recent.iter().copied().collect();
                    let heard = AudioClip {
                        samples: window.iter().copied().collect(),
                        sample_rate: vad_cfg.sample_rate,
                    };
                    // Audio keeps queueing in `rx` meanwhile, so nothing said is lost.
                    let score = score.unwrap_or_default();
                    if !self.wake_confirmed(&heard, &phrase, score).await {
                        detector.reset();
                        recent.clear();
                        window.clear();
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
                        self.chime(tones::done());
                    }
                }
                Decision::FollowUp => {
                    // The window stays open while this is judged; `follow_up` closes
                    // it only if the speech was meant for us.
                    let prefix: Vec<i16> = recent.iter().copied().collect();
                    self.follow_up(&mut rx, prefix, &coordinator, model.as_ref())
                        .await;
                }
            }
            detector.reset();
            recent.clear();
            window.clear();
            pending.clear();
            vad = Vad::new(vad_cfg);
            was_following = self.in_follow_up();
        }
    }
}
