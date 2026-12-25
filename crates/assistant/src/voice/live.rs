//! Live speech-to-speech sessions (OpenAI Realtime / Gemini Live).

use super::Voice;
use crate::{UiEvent, VoiceState};
use cc_audio::io::resample::{f32_to_i16, i16_to_f32, resample};
use cc_core::AgentEvent;
use cc_core::session::live::{self, LiveCall};
use cc_core::session::{Agent, LiveWords};
use cc_core::traits::RealtimeEvent;
use cc_core::traits::realtime::RealtimeConfig;
use tokio::sync::mpsc::UnboundedSender;

fn resample_i16(pcm: &[i16], from: u32, to: u32) -> Vec<i16> {
    if from == to {
        return pcm.to_vec();
    }
    f32_to_i16(&resample(&i16_to_f32(pcm), from, to))
}

/// Why a live session ended early: what the user is told after "Live voice
/// ended: ".
#[derive(Debug)]
pub(super) struct Ended(String);

impl From<cc_core::CoreError> for Ended {
    fn from(e: cc_core::CoreError) -> Self {
        Self(e.to_string())
    }
}

impl std::fmt::Display for Ended {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Voice {
    pub(super) async fn run_live(
        &self,
        mut agent: Agent,
        events: UnboundedSender<AgentEvent>,
    ) -> Result<(), Ended> {
        agent.tools = agent.tools.for_live();
        let provider = match self.cfg.voice.live_provider {
            cc_core::config::LiveProvider::OpenAi => cc_core::config::ProviderKind::OpenAi,
            cc_core::config::LiveProvider::Gemini => cc_core::config::ProviderKind::Gemini,
        };
        let key = self.secrets.get(provider).ok_or_else(|| {
            Ended(format!(
                "live voice needs a {} key: run `{}`",
                provider.key_name(),
                cc_core::app::current().command(&format!("key set {}", provider.key_name()))
            ))
        })?;
        let speaker = self
            .speaker
            .clone()
            .ok_or_else(|| Ended("no audio output device".into()))?;
        let model = cc_providers::realtime_model(&self.cfg.voice, key);
        let control = self.cfg.control.screen_context && self.cfg.control.allow_actions;
        let docs: Vec<String> = agent
            .tools
            .docs()
            .into_iter()
            .map(|d| format!("{}: {}", d.name, d.usage))
            .collect();
        let names = agent.tools.names();
        let now = cc_core::schedule::now_line(&jiff::ZonedDateTime::now());
        let memory = self.live_memory(&agent).await;
        let config = RealtimeConfig {
            instructions: live::live_instructions(
                control,
                &docs,
                &now,
                &memory,
                self.cfg.voice.describe_for_listening,
            ),
            voice: (!self.cfg.voice.live_voice.is_empty())
                .then(|| self.cfg.voice.live_voice.clone()),
            tools: live::declarations(&names),
        };
        self.notice(format!("Connecting to {}…", model.name()));
        let mut session = model.connect(config).await?;
        let mut incoming = session.events();
        let hub = self.hub()?;
        let mut chunks = hub.subscribe();
        let (hub_rate, in_rate) = (hub.rate(), session.input_rate());
        let out_rate = session.output_rate();
        self.state(VoiceState::Live);
        self.notice("Live: just talk. Click the mic to end.");
        let mut batch: Vec<i16> = Vec::new();
        // What he asked for himself is not asked again (downloads).
        let mut words = LiveWords::default();
        let batch_len = session.input_rate() as usize / 10; // 100 ms
        loop {
            tokio::select! {
                Some(chunk) = chunks.recv() => {
                    batch.extend(resample_i16(&chunk, hub_rate, in_rate));
                    if batch.len() >= batch_len {
                        session.send_audio(&batch).await?;
                        batch.clear();
                    }
                }
                event = incoming.recv() => {
                    let Some(event) = event else { break };
                    words.follow(&event);
                    match event {
                        RealtimeEvent::Audio(pcm) => speaker.push(&pcm, out_rate),
                        RealtimeEvent::SpeechStarted => speaker.interrupt(),
                        RealtimeEvent::UserTranscript(t) if !t.trim().is_empty() => {
                            if let Some(f) = self.on_live_speech.get() {
                                f(t.clone());
                            }
                            let _ = self.ui.send(UiEvent::UserSaid(t)).await;
                        }
                        RealtimeEvent::AssistantTranscript(t) => { let _ = self.ui.send(UiEvent::AssistantPartial(t)).await; }
                        RealtimeEvent::ToolCall { call_id, name, arguments } => {
                            let output = self.live_call(&agent, &mut *session, &name, &arguments, &mut words, &events).await;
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
        drop(chunks);
        let _ = session.close().await;
        Ok(())
    }

    /// The memory part of the instructions. The app cannot speak up in a live
    /// session, so the model says itself what it scheduled or will remember.
    async fn live_memory(&self, agent: &Agent) -> String {
        let Some(context) = &agent.context else {
            return String::new();
        };
        let core = context.render("").await.core;
        format!(
            "{core}In this live conversation the app stays silent: say yourself, briefly, when you \
             scheduled something and for what time, and answer a request to remember something with a \
             short \"okay\".\n"
        )
    }

    async fn live_call(
        &self,
        agent: &Agent,
        session: &mut dyn cc_core::traits::RealtimeSession,
        name: &str,
        arguments: &str,
        words: &mut LiveWords,
        events: &UnboundedSender<AgentEvent>,
    ) -> String {
        match live::decode(name, arguments) {
            LiveCall::Look(monitor) => {
                let Some(desktop) = agent
                    .desktop
                    .as_ref()
                    .filter(|_| self.cfg.control.screen_context)
                else {
                    return "screen context is off in settings".into();
                };
                match desktop.screenshot_of(monitor).await {
                    Ok(shot) => {
                        let _ = events.send(AgentEvent::Screen {
                            worker: 0,
                            jpeg: shot.jpeg.clone().into(),
                            width: shot.width,
                            height: shot.height,
                            shown: desktop.shown().await,
                        });
                        match session.send_image(&shot.jpeg).await {
                            Ok(()) => live::look_reply(&desktop.monitors().await, monitor),
                            Err(e) => format!("error: {e}"),
                        }
                    }
                    // The computer is locked: say why, and the session goes on.
                    Err(e) => live::look_failed(&e),
                }
            }
            LiveCall::Act(action) => live::run_action(agent, 0, *action, words, events).await,
            LiveCall::Invalid(e) => e,
        }
    }
}
