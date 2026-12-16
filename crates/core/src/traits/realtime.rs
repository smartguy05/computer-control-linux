//! Live, bidirectional voice sessions (OpenAI Realtime, Gemini Live).
//!
//! The session streams microphone PCM up and receives audio, transcripts and tool
//! calls down. Tool calls are bridged to the same [`crate::action::Action`]s the
//! chat loop uses (see `cc-core::session::live`).

use crate::error::Result;
use async_trait::async_trait;
use tokio::sync::mpsc;

/// Something the live model sent.
#[derive(Debug, Clone, PartialEq)]
pub enum RealtimeEvent {
    /// Assistant audio, mono PCM16 at the session's output rate.
    Audio(Vec<i16>),
    /// Partial transcript of what the user said.
    UserTranscript(String),
    /// Partial transcript of the assistant reply.
    AssistantTranscript(String),
    /// The model wants a tool run. Reply with [`RealtimeSession::send_tool_result`].
    ToolCall {
        call_id: String,
        name: String,
        arguments: String,
    },
    /// User started speaking (barge-in): stop playback.
    SpeechStarted,
    /// The assistant finished its reply.
    TurnComplete,
    /// Recoverable provider error.
    Error(String),
    /// The connection closed.
    Closed,
}

/// Configuration shared by live providers.
#[derive(Debug, Clone, PartialEq)]
pub struct RealtimeConfig {
    pub instructions: String,
    pub voice: Option<String>,
    /// Function declarations as JSON schema objects: `{name, description, parameters}`.
    pub tools: Vec<serde_json::Value>,
}

/// An open live session.
#[async_trait]
pub trait RealtimeSession: Send {
    /// Input sample rate the provider expects (PCM16 mono).
    fn input_rate(&self) -> u32;
    /// Output sample rate of [`RealtimeEvent::Audio`].
    fn output_rate(&self) -> u32;
    /// Stream microphone audio.
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<()>;
    /// Send a typed message instead of audio.
    async fn send_text(&mut self, text: &str) -> Result<()>;
    /// Attach a screenshot as context for the next reply.
    async fn send_image(&mut self, jpeg: &[u8]) -> Result<()>;
    /// Return a tool result.
    async fn send_tool_result(&mut self, call_id: &str, name: &str, output: &str) -> Result<()>;
    /// Take the receiver of incoming events (callable once).
    fn events(&mut self) -> mpsc::Receiver<RealtimeEvent>;
    /// Close the connection.
    async fn close(&mut self) -> Result<()>;
}

/// A provider that can open live sessions.
#[async_trait]
pub trait RealtimeModel: Send + Sync {
    fn name(&self) -> String;
    async fn connect(&self, config: RealtimeConfig) -> Result<Box<dyn RealtimeSession>>;
}
