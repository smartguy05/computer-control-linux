//! cc-audio: microphone, speaker, voice-activity detection, and local speech
//! engines (whisper.cpp for STT, piper / espeak-ng for TTS) run as subprocesses so
//! the main binary stays small and model files stay swappable.

pub mod exe;
pub mod io;
pub mod record;
pub mod stt;
mod temp;
pub mod tones;
pub mod tts;
pub mod vad;
pub mod wake;
pub mod wav;

pub use io::{MicHub, MicStatus, Microphone, Speaker};
pub use record::{
    record_more, record_more_noting, record_utterance, record_utterance_noting,
    record_utterance_with,
};
pub use vad::{Vad, VadConfig, VadEvent};
