//! The Gemini Live socket.

use super::{DEFAULT_MODEL, DEFAULT_VOICE, INPUT_RATE, OUTPUT_RATE, URL, events};
use crate::realtime::{WsSession, pcm_to_b64};
use async_trait::async_trait;
use base64::Engine;
use cc_core::Result;
use cc_core::traits::realtime::RealtimeConfig;
use cc_core::traits::{RealtimeEvent, RealtimeModel, RealtimeSession};
use tokio::sync::mpsc;

/// Factory for Gemini Live sessions.
pub struct GeminiLive {
    key: String,
    model: String,
}

impl GeminiLive {
    pub fn new(key: String, model: Option<String>) -> Self {
        Self {
            key,
            model: model.unwrap_or_else(|| DEFAULT_MODEL.into()),
        }
    }
}

#[async_trait]
impl RealtimeModel for GeminiLive {
    fn name(&self) -> String {
        format!("gemini-live/{}", self.model)
    }
    async fn connect(&self, config: RealtimeConfig) -> Result<Box<dyn RealtimeSession>> {
        let headers = [("x-goog-api-key", self.key.clone())];
        let mut ws = WsSession::connect(URL, &headers, events::map_event).await?;
        let voice = config.voice.clone().unwrap_or_else(|| DEFAULT_VOICE.into());
        ws.send(&events::setup_message(&self.model, &voice, &config))
            .await?;
        Ok(Box::new(Session { ws }))
    }
}

struct Session {
    ws: WsSession,
}

#[async_trait]
impl RealtimeSession for Session {
    fn input_rate(&self) -> u32 {
        INPUT_RATE
    }
    fn output_rate(&self) -> u32 {
        OUTPUT_RATE
    }
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<()> {
        self.ws.send(&events::audio_input(&pcm_to_b64(pcm))).await
    }
    async fn send_text(&mut self, text: &str) -> Result<()> {
        self.ws.send(&events::text_input(text)).await
    }
    async fn send_image(&mut self, jpeg: &[u8]) -> Result<()> {
        let b64 = base64::engine::general_purpose::STANDARD.encode(jpeg);
        self.ws.send(&events::image_input(&b64)).await
    }
    async fn send_tool_result(&mut self, call_id: &str, name: &str, output: &str) -> Result<()> {
        self.ws
            .send(&events::tool_response(call_id, name, output))
            .await
    }
    fn events(&mut self) -> mpsc::Receiver<RealtimeEvent> {
        self.ws.take_events()
    }
    async fn close(&mut self) -> Result<()> {
        self.ws.close().await
    }
}
