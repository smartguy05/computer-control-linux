//! Voice: hands-free wake word, one-shot listening, spoken replies, live sessions.
//!
//! The microphone is opened once ([`MicHub`]) and kept open, so a Bluetooth headset
//! is not flipped into call mode and back on every utterance.

pub mod adjust;
mod approval;
mod build;
mod carry;
pub mod carry_on;
mod cue;
mod ears;
pub mod echo;
pub mod engines;
mod follow_up;
pub mod gate;
mod greet;
mod hear;
mod hold;
pub mod hush;
pub mod idle;
mod intent;
mod listen;
mod live;
mod own;
pub mod pace;
mod paced;
pub mod sound;
mod speak;
mod state;
pub mod still;
mod stream;
pub mod stt;
mod tune;
mod turn;
mod wake;
mod working;

pub use adjust::{Tuning, VoiceCommand, voice_command};
pub use hush::{Hush, SilenceOnDrop};
pub use sound::{RecordingSounds, Sound, Sounds, Tone};
pub(crate) use speak::Started;
pub use still::{Patience, STILL_WORKING, StillWorking};
pub use working::Waiting;

use crate::Parts;
use crate::approve::Floor;
use crate::secrets::Secrets;
use crate::timing::TurnClock;
use crate::{UiEvent, VoiceState};
pub(crate) use build::tts_engines;
use build::turn_judge;
use cc_audio::MicHub;
use cc_audio::Speaker;
use cc_audio::tts::Fallback;
use cc_core::AgentEvent;
use cc_core::config::{Config, VoiceMode};
use cc_core::session::Confirmer;
use cc_core::traits::{Judge, SpeechRate, SpeechToText, TextToSpeech};
use cc_core::workers::Coordinator;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

enum Task {
    Idle,
    Listening(JoinHandle<()>),
    Live(JoinHandle<()>),
}

/// What [`Voice::stop`] ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Silenced {
    /// A line being said, or waiting to be.
    pub speech: bool,
    /// Any listening but for the wake word (`session::stop::Ended::listening`).
    pub listening: bool,
}

/// Owns the microphone, speaker and speech engines.
pub struct Voice {
    cfg: Config,
    ui: async_channel::Sender<UiEvent>,
    speaker: Option<Speaker>,
    stt: Arc<dyn SpeechToText>,
    /// Unprompted local whisper used to double-check wake word detections
    /// (never the cloud: `stt::wake_verifier`).
    verifier: Option<Arc<dyn SpeechToText>>,
    tts: Arc<dyn TextToSpeech>,
    /// Decides whether a pause means the user is done (`voice.turn_check`).
    judge: Option<Arc<dyn Judge>>,
    task: Mutex<Task>,
    hub: Mutex<Option<MicHub>>,
    /// Hands-free loop, when the wake word is on.
    hands_free: Mutex<Option<JoinHandle<()>>>,
    /// Listen for a follow-up (no wake word) until this time.
    follow_up_until: Mutex<Option<Instant>>,
    /// The enrolled wake phrase ("juniper"), when hands-free is on.
    wake_phrase: Option<String>,
    /// The state last shown, so a quiet finish never hides a recording in progress.
    shown: Mutex<VoiceState>,
    /// The last request submitted and the last reply given, for the follow-up check.
    last_exchange: Mutex<(String, String)>,
    /// Bumped to cancel the reply being spoken (see `speak.rs`).
    speech: AtomicU64,
    /// A reply is being generated or played.
    talking: AtomicBool,
    /// Spoken lines wait here for the one before to finish.
    queue: tokio::sync::Mutex<()>,
    /// Feeds the reply being spoken while the model writes it (see `stream.rs`).
    streaming: Mutex<Option<UnboundedSender<String>>>,
    /// Told what the user says in a live session (other requests show up as turns).
    on_live_speech: OnceLock<Arc<dyn Fn(String) + Send + Sync>>,
    /// Told each time speech was not understood ("I didn't catch that").
    on_not_caught: OnceLock<Arc<dyn Fn() + Send + Sync>>,
    /// Told of a stop he says to the voice itself (`on_spoken_stop`).
    on_spoken_stop: OnceLock<Arc<dyn Fn() + Send + Sync>>,
    /// Where the live session's key comes from.
    secrets: Arc<dyn Secrets>,
    /// Whether a spoken approval is asking or has the microphone, and its
    /// Stop (`approve::Floor`).
    floor: Floor,
    /// Told every line and tone made heard (`Parts::sounds`; tests).
    sounds: OnceLock<Arc<dyn Sounds>>,
    /// `voice.speech_rate`, shared with every engine ("talk slower").
    rate: SpeechRate,
    /// The session's spoken adjustments (rate, gain, short answers).
    tuning: Mutex<Tuning>,
    /// The last reply spoken, for "say that again".
    last_reply: Mutex<String>,
    /// When a line was last handed to the voice (the "still working" wait).
    last_line: Mutex<Option<tokio::time::Instant>>,
    /// When anything was last said, heard or done (the idle reminder).
    activity: Mutex<tokio::time::Instant>,
    /// The foreground turn's "still working" timer.
    working: Mutex<Option<JoinHandle<()>>>,
    /// Whether the OS cancels echo for the speaker in use, once the
    /// microphone is open (always false on Linux).
    echo_cancel: OnceLock<bool>,
    /// Where "shorter answers" is noted for later requests (`Parts::note`).
    note: OnceLock<crate::note::RequestNote>,
    /// When the stopped tone was last asked for (once per stop).
    last_stopped: Mutex<Option<Instant>>,
    /// Where this voice's part of each turn's time is noted (`timing.rs`).
    clock: TurnClock,
    /// Opens the session's connections when he starts talking (`on_warm`).
    on_warm: OnceLock<Arc<dyn Fn() + Send + Sync>>,
    /// The last command's carry-on window (`voice.carry_on_ms`, `carry.rs`).
    carry: Mutex<carry_on::CarryOn>,
    /// His learnt pace (`voice.adapt_pauses`, `pace.rs`); kept in memory,
    /// stored only by the session.
    pace: Mutex<pace::Pace>,
    /// Where his pace is kept (`keep_pace`: the session's `pace.json`).
    pace_store: OnceLock<Arc<cc_core::store_file::StoreFile<pace::Pace>>>,
    /// When our own voice and cues play, and whether the line playing names
    /// the wake word (`echo.rs`, `own.rs`).
    own: Mutex<echo::OwnVoice>,
    /// While he is heard, how long each recording lets our lines wait
    /// (`hold.rs`).
    hearing: Mutex<Vec<std::time::Duration>>,
    /// Lines begun so far: a recording a line begins in is not taken.
    lines: AtomicU64,
}

impl Voice {
    /// The voice described by `cfg`; keys for the OpenAI voice, the turn check
    /// and live sessions come from `secrets`.
    pub fn new(
        cfg: &Config,
        ui: async_channel::Sender<UiEvent>,
        secrets: Arc<dyn Secrets>,
    ) -> Arc<Self> {
        let speaker = Speaker::open_on(&cfg.voice.output_device)
            .map_err(|e| tracing::warn!("no audio output: {e}"))
            .ok();
        // Hint speech to text with the wake word so "Juniper" is not heard as
        // "tuniper"; the cloud first under `voice.stt = "openai"` (`stt.rs`).
        let wake_phrase = cfg
            .voice
            .wake
            .then(cc_audio::wake::enroll::default_path)
            .flatten()
            .and_then(|p| cc_audio::wake::enroll::phrase(&p));
        let stt = Arc::new(stt::engines(cfg, secrets.as_ref(), wake_phrase.clone()));
        let rate = SpeechRate::new(cfg.voice.speech_rate);
        let own = Mutex::new(echo::OwnVoice::new(wake_phrase.as_deref()));
        Arc::new(Self {
            cfg: cfg.clone(),
            ui,
            speaker,
            stt,
            verifier: stt::wake_verifier(cfg).map(|v| Arc::new(v) as Arc<dyn SpeechToText>),
            tts: Arc::new(Fallback(tts_engines(cfg, secrets.as_ref(), &rate))),
            judge: turn_judge(cfg, secrets.as_ref()),
            task: Mutex::new(Task::Idle),
            hub: Mutex::new(None),
            hands_free: Mutex::new(None),
            follow_up_until: Mutex::new(None),
            wake_phrase,
            shown: Mutex::new(VoiceState::Idle),
            last_exchange: Mutex::new(Default::default()),
            speech: AtomicU64::new(0),
            talking: AtomicBool::new(false),
            queue: tokio::sync::Mutex::new(()),
            streaming: Mutex::new(None),
            on_live_speech: OnceLock::new(),
            on_not_caught: OnceLock::new(),
            on_spoken_stop: OnceLock::new(),
            secrets,
            floor: Floor::new(),
            sounds: OnceLock::new(),
            tuning: Mutex::new(Tuning::new(rate.get())),
            rate,
            last_reply: Mutex::new(String::new()),
            last_line: Mutex::new(None),
            activity: Mutex::new(tokio::time::Instant::now()),
            working: Mutex::new(None),
            echo_cancel: OnceLock::new(),
            last_stopped: Mutex::new(None),
            note: OnceLock::new(),
            clock: TurnClock::new(),
            on_warm: OnceLock::new(),
            carry: Mutex::new(carry_on::CarryOn::new(std::time::Duration::from_millis(
                cfg.voice.carry_on_ms.into(),
            ))),
            pace: Mutex::new(pace::Pace::default()),
            pace_store: OnceLock::new(),
            own,
            hearing: Mutex::new(Vec::new()),
            lines: AtomicU64::new(0),
        })
    }

    /// The floor spoken approvals mark while they ask and open while they
    /// listen; the hands-free loop yields the microphone while it is open, and
    /// [`stop`](Self::stop) ends the question.
    pub fn floor(&self) -> Floor {
        self.floor.clone()
    }

    /// The turn clock this voice stamps (wake word, listening, end of speech,
    /// transcript, first audio); the session reads it at each turn's end.
    pub fn clock(&self) -> &TurnClock {
        &self.clock
    }

    /// The enrolled wake phrase, when hands-free is on (removed from answers).
    pub fn wake_phrase(&self) -> Option<&str> {
        self.wake_phrase.as_deref()
    }

    /// Run `f` on everything the user says in a live session.
    pub fn on_live_speech(&self, f: Arc<dyn Fn(String) + Send + Sync>) {
        let _ = self.on_live_speech.set(f);
    }

    /// Run `f` when the user starts talking to the assistant (the wake word, the
    /// Talk key), to open connections while he speaks: the session warms the
    /// model's and speech to text's (nothing of his is sent).
    pub fn on_warm(&self, f: Arc<dyn Fn() + Send + Sync>) {
        let _ = self.on_warm.set(f);
    }

    /// Run `f` each time speech was not understood (problem reports count them).
    pub fn on_not_caught(&self, f: Arc<dyn Fn() + Send + Sync>) {
        let _ = self.on_not_caught.set(f);
    }

    fn state(&self, s: VoiceState) {
        *self.shown.lock().unwrap() = s;
        let _ = self.ui.try_send(UiEvent::Voice(s));
    }

    /// Idle, or Armed when the hands-free loop is waiting for the wake word
    /// (FollowUp while a follow-up needs no wake word).
    fn rest_state(&self) -> VoiceState {
        let armed = self
            .hands_free
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|h| !h.is_finished());
        let following = self
            .follow_up_until
            .lock()
            .unwrap()
            .is_some_and(|t| t > Instant::now());
        if armed && following {
            VoiceState::FollowUp
        } else if armed {
            VoiceState::Armed
        } else {
            VoiceState::Idle
        }
    }

    pub(crate) fn notice(&self, text: impl Into<String>) {
        let _ = self.ui.try_send(UiEvent::Notice(text.into()));
    }

    /// The shared microphone, opened on first use and then kept open.
    fn hub(&self) -> cc_core::Result<MicHub> {
        let mut hub = self.hub.lock().unwrap();
        if let Some(h) = hub.as_ref() {
            return Ok(h.clone());
        }
        let h = MicHub::start(&self.cfg.voice.input_device, cc_audio::stt::whisper::RATE)?;
        let output = &self.cfg.voice.output_device;
        let cancels = h.os_echo_cancel_for(output);
        if self.echo_cancel.set(cancels).is_ok() {
            tracing::info!("{}", echo::startup_line(cancels, output));
        }
        *hub = Some(h.clone());
        Ok(h)
    }

    pub fn live_active(&self) -> bool {
        matches!(*self.task.lock().unwrap(), Task::Live(ref h) if !h.is_finished())
    }

    /// Mic button / hotkey.
    pub fn toggle(
        self: &Arc<Self>,
        coordinator: Arc<Coordinator>,
        parts: Parts,
        confirmer: Arc<dyn Confirmer>,
        events: UnboundedSender<AgentEvent>,
    ) {
        if self.is_speaking() {
            self.interrupt_speech();
            self.state(self.rest_state());
            return;
        }
        let mut task = self.task.lock().unwrap();
        match &*task {
            Task::Listening(h) | Task::Live(h) if !h.is_finished() => {
                h.abort();
                *task = Task::Idle;
                self.state(self.rest_state());
                return;
            }
            _ => {}
        }
        let me = self.clone();
        *task = match self.cfg.voice.mode {
            VoiceMode::Off => {
                self.notice("Voice is off (set voice.mode in the config)");
                Task::Idle
            }
            VoiceMode::Pipeline => {
                Task::Listening(tokio::spawn(
                    async move { me.listen_once(coordinator).await },
                ))
            }
            VoiceMode::Live => Task::Live(tokio::spawn(async move {
                if let Err(e) = me.run_live(parts.agent(confirmer), events).await {
                    me.notice(format!("Live voice ended: {e}"));
                }
                me.state(me.rest_state());
            })),
        };
    }

    /// Stop listening, speaking, any spoken question, any live session and the
    /// "still working" timer. Hands-free stays armed. Says what it ended (not
    /// implemented yet: always nothing).
    pub fn stop(&self) -> Silenced {
        // First, so a question cut off by the interruption below ends as
        // stopped, not as unheard.
        self.floor.stop();
        self.interrupt_speech();
        let mut task = self.task.lock().unwrap();
        if let Task::Listening(h) | Task::Live(h) = &*task {
            h.abort();
        }
        *task = Task::Idle;
        *self.follow_up_until.lock().unwrap() = None;
        // Stopped: what he says next is a new command, never joined to it.
        self.carry.lock().unwrap().close(carry_on::Closed::Over);
        // A stopped turn may still wait for its model reply: never "Still
        // working on it." after the stopped tone.
        if let Some(timer) = self.working.lock().unwrap().take() {
            timer.abort();
        }
        self.state(self.rest_state());
        Silenced::default()
    }

    /// Run `f` when he says stop to the voice itself (over our own line, or
    /// going on after a command), in place of the voice stopping by itself: the
    /// session then stops everything, as for the Stop key. Without one the
    /// voice stops itself and the turn, as before. Set once.
    pub fn on_spoken_stop(&self, f: Arc<dyn Fn() + Send + Sync>) {
        let _ = self.on_spoken_stop.set(f);
    }

    /// Turn everything off, including hands-free listening (quit).
    pub fn shutdown(&self) {
        self.stop();
        if let Some(h) = self.hands_free.lock().unwrap().take() {
            h.abort();
        }
        self.hub.lock().unwrap().take();
    }
}

#[cfg(test)]
mod stop_tests;
