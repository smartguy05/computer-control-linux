//! Taking spoken commands: on the Talk button, or hands-free after the wake word.

use super::cue::PauseCue;
use super::ears::Ears;
use super::gate::{self, Decision};
use super::own::StopCheck;
use super::wake::Woke;
use super::{Task, Tone, Voice};
use crate::{UiEvent, VoiceState};
use cc_audio::wake::{WakeDetector, enroll};
use cc_audio::{MicHub, VadConfig, VadEvent, record_utterance_noting};
use cc_core::config::VoiceMode;
use cc_core::traits::{AudioClip, ChatModel};
use cc_core::workers::Coordinator;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

impl Voice {
    pub(super) fn vad_config(&self) -> VadConfig {
        VadConfig {
            silence_ms: self.silence_ms(),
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
        // A new command: nothing measured before it is its own.
        self.clock.dropped();
        self.warm();
        // Talk button or key: a soft tock says it is listening, so the user need not
        // look at the pill. It is quiet and short; whisper ignores it.
        self.chime(Tone::Listening);
        let wait = Duration::from_secs(8);
        self.until_stopped(self.command(&mut rx, Vec::new(), wait, None, false, &coordinator))
            .await;
    }

    /// Record until the user stops talking, transcribe, submit.
    /// With `wake`, the wake phrase is removed from the start of the transcript, and
    /// if nothing is left (the user said only the name and paused) it listens again.
    /// With `cue`, a soft tock plays if the user pauses after the wake word (never
    /// when they say the command in one breath; see `cue.rs`).
    /// Returns whether a command was submitted.
    pub(super) async fn command(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        wait: Duration,
        wake: Option<&str>,
        cue: bool,
        coordinator: &Coordinator,
    ) -> bool {
        let wake = wake.map(|phrase| Wake {
            phrase,
            over_us: false,
        });
        let heard = self.record_command(rx, prefix, wait, wake, cue).await;
        self.take_command(heard, coordinator).await
    }

    /// Submit what [`record_command`](Self::record_command) heard, or say it
    /// was not caught. Returns whether a command was submitted.
    pub(super) async fn take_command(&self, heard: Heard, coordinator: &Coordinator) -> bool {
        match heard {
            Heard::Text(text) => {
                let taken = self.unless_stopped(|| {
                    // The end of what they said was accepted.
                    self.chime(Tone::Heard);
                    self.last_exchange.lock().unwrap().0 = text.clone();
                    let _ = self.ui.try_send(UiEvent::UserSaid(text.clone()));
                    if self.submit_timed(&text, coordinator) {
                        // He may not have finished: going on soon joins the words.
                        self.carry.lock().unwrap().sent(&text, Instant::now());
                    }
                });
                taken.is_some()
            }
            Heard::Nothing => {
                self.clock.dropped();
                self.notice("I didn't catch that.");
                if let Some(f) = self.on_not_caught.get() {
                    f();
                }
                false
            }
            Heard::Failed(e) => {
                self.clock.dropped();
                self.notice(e);
                false
            }
        }
    }

    /// Submit `text`, stamped for the turn clock; its stamps are dropped when
    /// it starts no foreground turn (a background request, a steering note, a
    /// voice command the interceptor handled), so they never reach a later one.
    /// Returns whether it started (or queued) a foreground turn.
    pub(super) fn submit_timed(&self, text: &str, coordinator: &Coordinator) -> bool {
        self.clock.submitted(Instant::now());
        let foreground = coordinator.submit_foreground(text);
        if !foreground {
            self.clock.dropped();
        }
        foreground
    }

    /// Record and transcribe one command (see [`command`](Self::command)),
    /// submitting nothing.
    pub(super) async fn record_command(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        wait: Duration,
        wake: Option<Wake<'_>>,
        cue: bool,
    ) -> Heard {
        // Our lines wait while he is heard (`hold.rs`); one that begins
        // anyway would be in the clip, so then nothing is taken.
        let _hearing = self.hearing_him(self.command_hold());
        let seen = self.lines_begun();
        tokio::select! {
            heard = self.record_command_now(rx, prefix, wait, wake, cue) => heard,
            () = self.until_new_line(seen) => {
                tracing::info!("hands-free: the assistant began speaking as he spoke; not taken");
                self.clock.dropped();
                self.state(self.rest_state());
                Heard::Nothing
            }
        }
    }

    /// [`record_command`](Self::record_command) with no line beginning.
    async fn record_command_now(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        wait: Duration,
        wake: Option<Wake<'_>>,
        cue: bool,
    ) -> Heard {
        let mut prefix = Some(prefix);
        let attempts = if wake.is_some() { 2 } else { 1 };
        let vad = self.vad_config();
        let mut pause = cue.then(|| PauseCue::new(vad.sample_rate));
        for attempt in 0..attempts {
            self.state(VoiceState::Listening);
            let listening = Instant::now();
            self.clock.listening(listening);
            let result = async {
                let on_frame = |f: &[i16], e: VadEvent, _| {
                    if pause.as_mut().is_some_and(|p| p.push(f, e)) {
                        self.chime(Tone::Listening);
                    }
                };
                let learn = |ms, at| self.learn_pause(ms, at);
                let mut clip = record_utterance_noting(rx, vad, wait, on_frame, learn).await?;
                let speech_end = Instant::now();
                if attempt > 0 {
                    // He said only the name, then the command: the wait for
                    // it is listening, not speech to text.
                    self.clock.listened_more(speech_end - listening);
                }
                self.clock.speech_ended(speech_end);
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
                    // Our words before his name are not his command.
                    // Only the first recording holds the pre-roll.
                    Some(w) if w.over_us && attempt == 0 => gate::after_wake(&t, w.phrase),
                    Some(w) => gate::strip_wake(&t, w.phrase),
                    None => t,
                },
                Err(e) => return Heard::Failed(e.to_string()),
            };
            if !gate::is_noise(&text) {
                return Heard::Text(text);
            }
        }
        Heard::Nothing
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

    pub(crate) fn in_follow_up(&self) -> bool {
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
        tracing::info!("hands-free: listening for the wake word");
        self.hands_free_on(&mut detector, &mut rx, &coordinator, model.as_ref())
            .await;
    }

    /// The hands-free loop over `rx` until the microphone closes.
    pub(super) async fn hands_free_on(
        &self,
        detector: &mut impl super::ears::Wake,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        coordinator: &Coordinator,
        model: &dyn ChatModel,
    ) {
        let mut ears = Ears::new(self.vad_config());
        // A wake detection in our own guarded line (`own.rs`): what the stop
        // check still collects, then its transcription, which runs while
        // every chunk still goes through the gate.
        let mut collecting: Option<StopCheck> = None;
        let mut checking: Option<Pin<Box<dyn Future<Output = ()> + Send + '_>>> = None;
        loop {
            let chunk = tokio::select! {
                () = async { checking.as_mut().expect("a check runs").await }, if checking.is_some() => {
                    checking = None;
                    continue;
                }
                chunk = rx.recv() => chunk,
            };
            let Some(chunk) = chunk else { break };
            if let Some(clip) = collecting.as_mut().and_then(|c| c.push(&chunk)) {
                collecting = None;
                checking = Some(Box::pin(self.stop_check(clip, coordinator)));
            }
            // Yields while the Talk button records or a spoken approval listens
            // (its answer is never also a wake word, a follow-up or a command).
            let (decision, score) = self.gate(&mut ears, detector, &chunk);
            match decision {
                Decision::Nothing => continue,
                Decision::Wake => {
                    // His own wake word: a stop check over our line is moot.
                    collecting = None;
                    checking = None;
                    let phrase = detector.phrase().to_string();
                    let prefix = ears.prefix();
                    let heard = ears.heard();
                    // Audio keeps queueing in `rx` meanwhile, so nothing said is lost.
                    let score = score.unwrap_or_default();
                    // Keep every sample from here on, so "Juniper, open my email" works in
                    // one breath. The pill shows Listening at once; a doubtful detection
                    // is checked before anything is recorded (`wake.rs`); the tock plays
                    // only if they pause (it plays over the recording, where whisper
                    // hears a tone, not words).
                    let woke = self
                        .wake_command(rx, prefix, heard, &phrase, score, coordinator)
                        .await;
                    if woke == Woke::LookAlike {
                        // Everything said since is still queued for the detector.
                        detector.reset();
                        ears.forget();
                        continue;
                    }
                }
                Decision::OwnWake => {
                    // Our own line names the wake word (`echo.rs`): never a
                    // barge-in; only a stop said over it is taken, checked
                    // while the loop goes on.
                    tracing::info!("hands-free: the wake word in our own line; not a barge-in");
                    if self.checks_stops() && collecting.is_none() && checking.is_none() {
                        collecting = Some(StopCheck::new(ears.heard()));
                    }
                }
                Decision::FollowUp => {
                    // The window stays open while this is judged; `follow_up` closes
                    // it only if the speech was meant for us.
                    let prefix = ears.prefix_clean();
                    self.follow_up(rx, prefix, coordinator, model).await;
                }
                Decision::CarryOn => {
                    // He went on just after his command was sent: no wake
                    // word and no "was that for me?" check (`carry.rs`).
                    let prefix = ears.prefix_clean();
                    self.carry_on(rx, prefix, coordinator).await;
                }
            }
            detector.reset();
            ears.restart(self.in_follow_up());
        }
    }
}

/// The wake word a command was taken after.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wake<'a> {
    /// The enrolled phrase, removed from the transcript.
    pub phrase: &'a str,
    /// Said over our own voice (a barge-in): what came before the name is
    /// ours (`gate::after_wake`).
    pub over_us: bool,
}

/// What one recorded command came to.
pub(super) enum Heard {
    /// Words to submit (the wake phrase already removed).
    Text(String),
    /// Only noise or silence.
    Nothing,
    /// Recording or transcribing failed: what to tell him.
    Failed(String),
}
