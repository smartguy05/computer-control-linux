//! Gemini Live API (BidiGenerateContent over WebSocket).
//! Input PCM16 16 kHz, output PCM16 24 kHz.

mod events;
mod session;

pub use events::{map_event, setup_message};
pub use session::GeminiLive;

/// Native-audio Live model. Model names change often: override with `voice.live_model`.
pub const DEFAULT_MODEL: &str = "gemini-2.5-flash-native-audio-preview-09-2025";
pub const DEFAULT_VOICE: &str = "Kore";
pub const URL: &str =
    "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
pub const INPUT_RATE: u32 = 16_000;
pub const OUTPUT_RATE: u32 = 24_000;
