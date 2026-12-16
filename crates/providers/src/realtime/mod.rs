//! Live speech-to-speech sessions over WebSocket.
//!
//! Each provider has `events.rs` (pure JSON ↔ [`RealtimeEvent`] mapping, unit-tested)
//! and `session.rs` (the socket). Audio is mono PCM16 little-endian, base64 on the wire.

pub mod gemini;
pub mod openai;
mod socket;

pub use socket::{WsSession, pcm_from_b64, pcm_to_b64};
