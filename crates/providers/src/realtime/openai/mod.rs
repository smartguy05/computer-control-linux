//! OpenAI Realtime API (GA protocol, WebSocket). PCM16 mono 24 kHz both ways.

mod events;
pub mod pace;
mod session;
mod tts;

pub use events::{map_event, session_update};
pub use session::OpenAiRealtime;
pub use tts::{CONNECT_TIMEOUT, FIRST_AUDIO_TIMEOUT, RealtimeTts};

pub const DEFAULT_MODEL: &str = "gpt-realtime-2";
pub const DEFAULT_VOICE: &str = "marin";
/// Small, cheap realtime model used only to read replies aloud (the `/v1/audio/speech`
/// models shut down on 2027-01-06; OpenAI points to this one instead).
pub const TTS_MODEL: &str = "gpt-realtime-2.1-mini";
pub const URL: &str = "wss://api.openai.com/v1/realtime";
pub const RATE: u32 = 24_000;
