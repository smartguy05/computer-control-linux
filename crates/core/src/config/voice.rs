//! `[voice]`: the microphone, speech to text, the reply voice and live speech.

use super::default_data_file;
use serde::{Deserialize, Serialize};

/// How voice works.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceMode {
    /// No microphone; text only.
    Off,
    /// Local STT → chat model → local TTS. Works with every provider.
    #[default]
    Pipeline,
    /// Streaming speech-to-speech API (OpenAI Realtime or Gemini Live).
    Live,
}

/// Which live API to use in [`VoiceMode::Live`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LiveProvider {
    #[default]
    OpenAi,
    Gemini,
}

/// Which engine reads replies aloud in pipeline mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TtsEngine {
    /// Local piper (falls back to espeak-ng). Free and offline.
    #[default]
    Piper,
    /// OpenAI realtime voice: natural, small per-reply cost, needs the openai key.
    /// Falls back to piper when offline or without a key.
    OpenAi,
}

/// Speech settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    pub mode: VoiceMode,
    /// Speak replies aloud.
    pub speak_replies: bool,
    /// Ask the model to stream its reply, so a spoken answer starts with its first
    /// sentence and the caption grows as it is written.
    pub stream_replies: bool,
    /// Also say what is happening out of sight ("Searching the web for …",
    /// "Working on that in the background").
    pub narrate: bool,
    /// whisper.cpp CLI binary (`whisper-cli`) and model file.
    pub whisper_bin: String,
    pub whisper_model: String,
    /// piper binary and `.onnx` voice.
    pub piper_bin: String,
    pub piper_voice: String,
    pub live_provider: LiveProvider,
    /// Model id for the live API; empty = provider default.
    pub live_model: String,
    /// Voice name for the live API; empty = provider default.
    pub live_voice: String,
    /// Stop recording after this much trailing silence.
    pub silence_ms: u32,
    /// After a few seconds of talking, allow pauses up to this long (to think)
    /// before the command is taken as finished.
    pub long_pause_ms: u32,
    /// Longest a single spoken command may run (seconds, pauses count). A safety
    /// stop: a command normally ends when you stop talking.
    pub max_command_secs: u32,
    /// When you pause, ask OpenAI's Decisions API whether you sound finished, and keep
    /// listening if not (needs an OpenAI key; sends the words heard so far).
    pub turn_check: bool,
    /// After a pause that sounds unfinished, wait this much longer for you to go on.
    pub thinking_pause_ms: u32,
    /// Microphone: part of the device name (empty = system default). Pick a
    /// webcam/USB/built-in mic so a Bluetooth headset is not forced into call mode.
    pub input_device: String,
    /// Speaker: part of the device name (empty = system default).
    pub output_device: String,
    /// Engine for spoken replies.
    pub tts: TtsEngine,
    /// Voice for `tts = "openai"`; empty = provider default.
    pub tts_voice: String,
    /// Delivery guidance for `tts = "openai"`, e.g. "warm, relaxed, a little brisk".
    pub tts_style: String,
    /// Hands-free: listen (locally) for your wake word instead of clicking Talk.
    /// Set it up with `cclinux wakeword setup`.
    pub wake: bool,
    /// Wake word sensitivity, 0–1. Raise it if it triggers by itself, lower it if it
    /// misses you.
    pub wake_threshold: f32,
    /// Double-check each detection with local whisper (rejects look-alikes such as
    /// "paper" for "juniper"; adds about a second before the chime).
    pub wake_verify: bool,
    /// After a reply or a silent action, keep listening this long for a follow-up without the wake word.
    /// Each thing heard is checked first ("was that said to me?"), so musing aloud
    /// does nothing and a long window is safe.
    pub follow_up_ms: u32,
    /// How long that check may take before the speech is accepted anyway.
    pub follow_up_check_ms: u32,
    /// Say a short hello (naming the wake word) when the app starts.
    pub greet: bool,
    /// Loudness of the soft "listening" and "didn't catch that" cues (0 = none,
    /// 1 = normal, up to 2).
    pub cue_volume: f32,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        let app = crate::app::current();
        Self {
            mode: VoiceMode::Pipeline,
            speak_replies: true,
            stream_replies: true,
            narrate: true,
            whisper_bin: "whisper-cli".into(),
            whisper_model: default_data_file(app, "models/ggml-base.en.bin"),
            piper_bin: "piper".into(),
            piper_voice: default_data_file(app, "voices/en_US-lessac-medium.onnx"),
            live_provider: LiveProvider::OpenAi,
            live_model: String::new(),
            live_voice: String::new(),
            silence_ms: 900,
            long_pause_ms: 1600,
            max_command_secs: 120,
            turn_check: false,
            thinking_pause_ms: 4000,
            input_device: String::new(),
            output_device: String::new(),
            tts: TtsEngine::Piper,
            tts_voice: String::new(),
            tts_style: String::new(),
            wake: false,
            wake_threshold: 0.45,
            wake_verify: true,
            follow_up_ms: 30000,
            follow_up_check_ms: 3000,
            greet: true,
            cue_volume: 1.0,
        }
    }
}
