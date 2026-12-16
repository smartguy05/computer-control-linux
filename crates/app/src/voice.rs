//! Voice: one-shot listening (pipeline mode), spoken replies, and live sessions.

use crate::wiring::Parts;
use cc_audio::stt::WhisperCli;
use cc_audio::tts::{Espeak, Fallback, Piper};
use cc_audio::{Microphone, Speaker, VadConfig, record_utterance};
use cc_core::AgentEvent;
use cc_core::config::{Config, VoiceMode, expand_home};
use cc_core::session::live::{self, LiveCall};
use cc_core::session::{Agent, Confirmer};
use cc_core::traits::realtime::RealtimeConfig;
use cc_core::traits::{RealtimeEvent, SpeechToText, TextToSpeech};
use cc_core::workers::Coordinator;
use cc_ui::{UiEvent, VoiceState};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

enum Task {
    Idle,
    Listening(JoinHandle<()>),
    Live(JoinHandle<()>),
}

/// Owns the microphone, speaker and speech engines.
pub struct Voice {
    cfg: Config,
    ui: async_channel::Sender<UiEvent>,
    speaker: Option<Speaker>,
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    task: Mutex<Task>,
}

impl Voice {
    pub fn new(cfg: &Config, ui: async_channel::Sender<UiEvent>) -> Arc<Self> {
        let speaker = Speaker::open()
            .map_err(|e| tracing::warn!("no audio output: {e}"))
            .ok();
        let stt = Arc::new(WhisperCli::new(
            cfg.voice.whisper_bin.clone(),
            expand_home(&cfg.voice.whisper_model),
        ));
        let tts = Arc::new(Fallback(vec![
            Box::new(Piper {
                bin: cfg.voice.piper_bin.clone(),
                voice: expand_home(&cfg.voice.piper_voice),
            }),
            Box::new(Espeak::default()),
        ]));
        Arc::new(Self {
            cfg: cfg.clone(),
            ui,
            speaker,
            stt,
            tts,
            task: Mutex::new(Task::Idle),
        })
    }

    fn state(&self, s: VoiceState) {
        let _ = self.ui.try_send(UiEvent::Voice(s));
    }

    fn notice(&self, text: impl Into<String>) {
        let _ = self.ui.try_send(UiEvent::Notice(text.into()));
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
        if let Some(s) = &self.speaker
            && s.is_playing()
        {
            s.interrupt();
            self.state(VoiceState::Idle);
            return;
        }
        let mut task = self.task.lock().unwrap();
        match &*task {
            Task::Listening(h) | Task::Live(h) if !h.is_finished() => {
                h.abort();
                *task = Task::Idle;
                self.state(VoiceState::Idle);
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
                me.state(VoiceState::Idle);
            })),
        };
    }

    /// Stop listening, speaking and any live session.
    pub fn stop(&self) {
        if let Some(s) = &self.speaker {
            s.interrupt();
        }
        let mut task = self.task.lock().unwrap();
        if let Task::Listening(h) | Task::Live(h) = &*task {
            h.abort();
        }
        *task = Task::Idle;
        self.state(VoiceState::Idle);
    }

    async fn listen_once(&self, coordinator: Arc<Coordinator>) {
        self.state(VoiceState::Listening);
        let result = async {
            let (mic, mut chunks) = Microphone::start(cc_audio::stt::whisper::RATE)?;
            let cfg = VadConfig {
                silence_ms: self.cfg.voice.silence_ms,
                ..VadConfig::default()
            };
            let clip = record_utterance(&mut chunks, cfg, Duration::from_secs(8)).await;
            drop(mic);
            let clip = clip?;
            self.state(VoiceState::Thinking);
            self.stt.transcribe(&clip).await
        }
        .await;
        self.state(VoiceState::Idle);
        match result {
            Ok(text) if !text.trim().is_empty() => {
                let _ = self.ui.send(UiEvent::UserSaid(text.clone())).await;
                coordinator.submit(&text);
            }
            Ok(_) => self.notice("I didn't catch that."),
            Err(e) => self.notice(e.to_string()),
        }
    }

    /// Speak a reply (pipeline mode). Does nothing in live mode or without a speaker.
    pub async fn speak(&self, text: &str) {
        let Some(speaker) = &self.speaker else { return };
        if !self.cfg.voice.speak_replies
            || self.cfg.voice.mode == VoiceMode::Off
            || self.live_active()
            || text.trim().is_empty()
        {
            return;
        }
        match self.tts.synthesize(text).await {
            Ok(clip) => {
                self.state(VoiceState::Speaking);
                speaker.play(&clip);
                speaker.wait().await;
                self.state(VoiceState::Idle);
            }
            Err(e) => tracing::warn!("text to speech failed: {e}"),
        }
    }

    async fn run_live(
        &self,
        agent: Agent,
        events: UnboundedSender<AgentEvent>,
    ) -> anyhow::Result<()> {
        let provider = match self.cfg.voice.live_provider {
            cc_core::config::LiveProvider::OpenAi => cc_core::config::ProviderKind::OpenAi,
            cc_core::config::LiveProvider::Gemini => cc_core::config::ProviderKind::Gemini,
        };
        let key = crate::secrets::get(provider).ok_or_else(|| {
            anyhow::anyhow!(
                "live voice needs a {} key: run `cclinux key set {}`",
                provider.key_name(),
                provider.key_name()
            )
        })?;
        let speaker = self
            .speaker
            .clone()
            .ok_or_else(|| anyhow::anyhow!("no audio output device"))?;
        let model = cc_providers::realtime_model(&self.cfg.voice, key);
        let control = self.cfg.control.screen_context && self.cfg.control.allow_actions;
        let docs: Vec<String> = agent
            .tools
            .docs()
            .into_iter()
            .map(|d| format!("{}: {}", d.name, d.usage))
            .collect();
        let names = agent.tools.names();
        let config = RealtimeConfig {
            instructions: live::live_instructions(control, &docs),
            voice: (!self.cfg.voice.live_voice.is_empty())
                .then(|| self.cfg.voice.live_voice.clone()),
            tools: live::declarations(&names),
        };
        self.notice(format!("Connecting to {}…", model.name()));
        let mut session = model.connect(config).await?;
        let mut incoming = session.events();
        let (mic, mut chunks) = Microphone::start(session.input_rate())?;
        let out_rate = session.output_rate();
        self.state(VoiceState::Live);
        self.notice("Live: just talk. Click the mic to end.");
        let mut batch: Vec<i16> = Vec::new();
        let batch_len = session.input_rate() as usize / 10; // 100 ms
        loop {
            tokio::select! {
                Some(chunk) = chunks.recv() => {
                    batch.extend(chunk);
                    if batch.len() >= batch_len {
                        session.send_audio(&batch).await?;
                        batch.clear();
                    }
                }
                event = incoming.recv() => {
                    let Some(event) = event else { break };
                    match event {
                        RealtimeEvent::Audio(pcm) => speaker.push(&pcm, out_rate),
                        RealtimeEvent::SpeechStarted => speaker.interrupt(),
                        RealtimeEvent::UserTranscript(t) if !t.trim().is_empty() => { let _ = self.ui.send(UiEvent::UserSaid(t)).await; }
                        RealtimeEvent::AssistantTranscript(t) => { let _ = self.ui.send(UiEvent::AssistantPartial(t)).await; }
                        RealtimeEvent::ToolCall { call_id, name, arguments } => {
                            let output = self.live_call(&agent, &mut *session, &name, &arguments, &events).await;
                            session.send_tool_result(&call_id, &name, &output).await?;
                        }
                        RealtimeEvent::TurnComplete => { let _ = events.send(AgentEvent::Finished { worker: 0 }); }
                        RealtimeEvent::Error(e) => self.notice(format!("Live: {e}")),
                        RealtimeEvent::Closed => break,
                        RealtimeEvent::UserTranscript(_) => {}
                    }
                }
            }
        }
        drop(mic);
        let _ = session.close().await;
        Ok(())
    }

    async fn live_call(
        &self,
        agent: &Agent,
        session: &mut dyn cc_core::traits::RealtimeSession,
        name: &str,
        arguments: &str,
        events: &UnboundedSender<AgentEvent>,
    ) -> String {
        match live::decode(name, arguments) {
            LiveCall::Look => {
                let Some(desktop) = agent
                    .desktop
                    .as_ref()
                    .filter(|_| self.cfg.control.screen_context)
                else {
                    return "screen context is off in settings".into();
                };
                match desktop.screenshot().await {
                    Ok(shot) => {
                        let _ = events.send(AgentEvent::Screen {
                            worker: 0,
                            jpeg: shot.jpeg.clone().into(),
                            width: shot.width,
                            height: shot.height,
                        });
                        match session.send_image(&shot.jpeg).await {
                            Ok(()) => "screenshot attached".into(),
                            Err(e) => format!("error: {e}"),
                        }
                    }
                    Err(e) => format!("error: {e}"),
                }
            }
            LiveCall::Act(action) => live::run_action(agent, 0, action, events).await,
            LiveCall::Invalid(e) => e,
        }
    }
}
