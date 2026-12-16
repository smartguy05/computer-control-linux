//! OpenAI Realtime API (GA protocol, WebSocket). PCM16 mono 24 kHz both ways.

mod events;
mod session;

pub use events::{map_event, session_update};
pub use session::OpenAiRealtime;

pub const DEFAULT_MODEL: &str = "gpt-realtime-2";
pub const DEFAULT_VOICE: &str = "marin";
pub const URL: &str = "wss://api.openai.com/v1/realtime";
pub const RATE: u32 = 24_000;
