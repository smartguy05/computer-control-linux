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

/// Which engine turns speech into text in pipeline mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SttEngine {
    /// Local whisper.cpp. Free and offline: nothing is sent anywhere.
    #[default]
    Whisper,
    /// OpenAI's transcription API: light on the CPU, needs the openai key.
    /// Spoken requests are sent to OpenAI. Falls back to local whisper for a
    /// clip when offline, without a key, or on an error (when it is installed).
    /// The wake word check stays local.
    OpenAi,
}

/// `voice.turn_check`: whether a pause is checked for "sounds unfinished".
///
/// Written `true`, `false` or `"if_key"` in the config file. `IfKey` is what the
/// eyes-free profile asks for: on only when an OpenAI key exists. cc-core cannot
/// see keys, so the assistant resolves it with [`TurnCheck::wanted`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "TurnCheckRepr", into = "TurnCheckRepr")]
pub enum TurnCheck {
    /// Pauses end commands (the default: nothing is sent to OpenAI).
    #[default]
    Off,
    /// Always check (warns and stays off without an OpenAI key).
    On,
    /// Check only when an OpenAI key exists, silently off otherwise.
    IfKey,
}

impl TurnCheck {
    /// Whether the turn check runs, given whether an OpenAI key exists.
    pub fn wanted(self, has_openai_key: bool) -> bool {
        match self {
            Self::Off => false,
            Self::On | Self::IfKey => has_openai_key,
        }
    }
}

/// How [`TurnCheck`] is written: a bool, or the word `"if_key"`.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum TurnCheckRepr {
    Bool(bool),
    Word(String),
}

impl TryFrom<TurnCheckRepr> for TurnCheck {
    type Error = String;
    fn try_from(r: TurnCheckRepr) -> Result<Self, String> {
        match r {
            TurnCheckRepr::Bool(true) => Ok(Self::On),
            TurnCheckRepr::Bool(false) => Ok(Self::Off),
            TurnCheckRepr::Word(w) if w == "if_key" => Ok(Self::IfKey),
            TurnCheckRepr::Word(w) => Err(format!(
                "turn_check must be true, false or \"if_key\", not {w:?}"
            )),
        }
    }
}

impl From<TurnCheck> for TurnCheckRepr {
    fn from(t: TurnCheck) -> Self {
        match t {
            TurnCheck::Off => Self::Bool(false),
            TurnCheck::On => Self::Bool(true),
            TurnCheck::IfKey => Self::Word("if_key".into()),
        }
    }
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
    /// Engine for speech to text (`"whisper"` or `"openai"`).
    pub stt: SttEngine,
    /// Transcription model for `stt = "openai"`; empty = provider default.
    pub stt_model: String,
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
    pub turn_check: TurnCheck,
    /// After a pause that sounds unfinished, wait this much longer for you to go on.
    pub thinking_pause_ms: u32,
    /// The turn check's graded wait: at or above this chance of being finished
    /// the command is sent at once (no added time).
    pub turn_send_at: f32,
    /// Below this chance the full `thinking_pause_ms` is waited; between the
    /// two bars a short wait (about 0.7 to 1.5 s, longer the more doubtful).
    pub turn_wait_below: f32,
    /// Hands-free: if you start talking again this soon after a command was
    /// sent (before it acted on the screen or began its reply), the turn is
    /// stopped and your words are joined and sent again. 0 = off.
    pub carry_on_ms: u32,
    /// Learn how long your pauses are and lengthen `silence_ms` for you, up to
    /// about 2 s (numbers only are kept). Off unless set or the eyes-free
    /// profile is on.
    pub adapt_pauses: bool,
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
    /// Play the sounds at all (`false` silences every one of them). On its
    /// own it covers the sounds cclinux has always made: listening, "didn't
    /// catch that", and the spoken approvals' waiting and stopped tones.
    pub cues: bool,
    /// Also tell the state by ear (SPEC §5.2): the heard, working and failed
    /// tones, the stopped tone on the Stop key, and "Still working on it." in
    /// a long silence. Off unless set or the eyes-free profile is on.
    pub state_cues: bool,
    /// How fast replies are spoken, 0.5 to 2.0 (1.0 = the voice's normal pace).
    /// Each engine applies it as far as it can; "talk slower" changes it for the session.
    pub speech_rate: f32,
    /// Also announce each on-screen step briefly before it runs ("Clicking Reply.").
    /// Steps that are asked about anyway stay silent.
    pub narrate_steps: bool,
    /// Describe the screen as to someone who cannot see it (a prompt rule).
    pub describe_for_listening: bool,
    /// Answer "talk slower", "louder", "say that again", "keep it short" and
    /// the like without a model call (SPEC §5.1), when replies are spoken.
    /// Off unless set or the eyes-free profile is on: they are ordinary
    /// requests otherwise.
    pub spoken_adjustments: bool,
    /// Remind the user of the wake word after this many quiet minutes (0 = never).
    pub idle_reminder_minutes: u32,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        let app = crate::app::current();
        Self {
            mode: VoiceMode::Pipeline,
            speak_replies: true,
            stream_replies: true,
            narrate: true,
            stt: SttEngine::Whisper,
            stt_model: String::new(),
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
            turn_check: TurnCheck::Off,
            thinking_pause_ms: 4000,
            turn_send_at: 0.8,
            turn_wait_below: 0.5,
            carry_on_ms: 0,
            adapt_pauses: false,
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
            cues: true,
            state_cues: false,
            speech_rate: 1.0,
            narrate_steps: false,
            describe_for_listening: false,
            spoken_adjustments: false,
            idle_reminder_minutes: 0,
        }
    }
}
