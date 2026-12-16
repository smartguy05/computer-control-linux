//! The OpenAI Realtime socket.

use super::{DEFAULT_MODEL, DEFAULT_VOICE, RATE, URL, events};
use crate::realtime::{WsSession, pcm_to_b64};
use async_trait::async_trait;
use base64::Engine;
use cc_core::Result;
use cc_core::traits::realtime::RealtimeConfig;
use cc_core::traits::{RealtimeEvent, RealtimeModel, RealtimeSession};
use serde_json::json;
use tokio::sync::mpsc;

/// Factory for OpenAI Realtime sessions.
pub struct OpenAiRealtime {
    key: String,
    model: String,
}

impl OpenAiRealtime {
    pub fn new(key: String, model: Option<String>) -> Self {
        Self {
            key,
            model: model.unwrap_or_else(|| DEFAULT_MODEL.into()),
        }
    }
}

#[async_trait]
impl RealtimeModel for OpenAiRealtime {
    fn name(&self) -> String {
        format!("openai-realtime/{}", self.model)
    }
    async fn connect(&self, config: RealtimeConfig) -> Result<Box<dyn RealtimeSession>> {
        let url = format!("{URL}?model={}", self.model);
        let headers = [("authorization", format!("Bearer {}", self.key))];
        let mut ws = WsSession::connect(&url, &headers, events::map_event).await?;
        let voice = config.voice.clone().unwrap_or_else(|| DEFAULT_VOICE.into());
        ws.send(&events::session_update(&self.model, &voice, &config))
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
        RATE
    }
    fn output_rate(&self) -> u32 {
        RATE
    }
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<()> {
        self.ws
            .send(&json!({"type":"input_audio_buffer.append","audio":pcm_to_b64(pcm)}))
            .await
    }
    async fn send_text(&mut self, text: &str) -> Result<()> {
        for msg in events::user_text(text) {
            self.ws.send(&msg).await?;
        }
        Ok(())
    }
    async fn send_image(&mut self, jpeg: &[u8]) -> Result<()> {
        let b64 = base64::engine::general_purpose::STANDARD.encode(jpeg);
        self.ws.send(&events::user_image(&b64)).await
    }
    async fn send_tool_result(&mut self, call_id: &str, _name: &str, output: &str) -> Result<()> {
        for msg in events::tool_output(call_id, output) {
            self.ws.send(&msg).await?;
        }
        Ok(())
    }
    fn events(&mut self) -> mpsc::Receiver<RealtimeEvent> {
        self.ws.take_events()
    }
    async fn close(&mut self) -> Result<()> {
        self.ws.close().await
    }
}
