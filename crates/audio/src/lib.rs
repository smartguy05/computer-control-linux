//! cc-audio: microphone, speaker, voice-activity detection, and local speech
//! engines (whisper.cpp for STT, piper / espeak-ng for TTS) run as subprocesses so
//! the main binary stays small and model files stay swappable.

pub mod io;
pub mod record;
pub mod stt;
pub mod tts;
pub mod vad;
pub mod wav;

pub use io::{Microphone, Speaker};
pub use record::record_utterance;
pub use vad::{Vad, VadConfig, VadEvent};
