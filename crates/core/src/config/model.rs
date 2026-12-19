//! Configuration data model. Every field has a default so partial files work.

use crate::action::Pace;
use serde::{Deserialize, Serialize};

/// Which chat provider answers planning steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    /// Offline canned replies, for trying the app without a key.
    #[default]
    Demo,
    Anthropic,
    /// OpenAI or any OpenAI-compatible Chat Completions endpoint.
    OpenAi,
    Gemini,
}

impl ProviderKind {
    /// Keyring entry / env var stem for this provider's API key.
    pub fn key_name(self) -> &'static str {
        match self {
            Self::Demo => "demo",
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::Gemini => "gemini",
        }
    }

    /// Environment variable checked before the keyring.
    pub fn env_var(self) -> &'static str {
        match self {
            Self::Demo => "",
            Self::Anthropic => "ANTHROPIC_API_KEY",
            Self::OpenAi => "OPENAI_API_KEY",
            Self::Gemini => "GEMINI_API_KEY",
        }
    }

    /// A sensible default model id.
    pub fn default_model(self) -> &'static str {
        match self {
            Self::Demo => "demo",
            Self::Anthropic => "claude-sonnet-5-5",
            Self::OpenAi => "gpt-6.3-astra",
            Self::Gemini => "gemini-flash-latest",
        }
    }

    /// Model for quick yes/no judgements (OpenAI's Decisions API), if the provider has one.
    pub fn default_decision_model(self) -> Option<&'static str> {
        match self {
            Self::OpenAi => Some("gpt-6-luna"),
            Self::Gemini | Self::Demo | Self::Anthropic => None,
        }
    }

    /// The default model for making pictures, for providers that can.
    pub fn default_image_model(self) -> Option<&'static str> {
        match self {
            Self::OpenAi => Some("gpt-image-2.6-flare"),
            Self::Gemini => Some("gemini-nano-banana-3"),
            Self::Demo | Self::Anthropic => None,
        }
    }
}

/// Chat model settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelConfig {
    pub provider: ProviderKind,
    /// Empty means [`ProviderKind::default_model`].
    pub model: String,
    /// Override the API base URL (e.g. a local OpenAI-compatible server).
    pub endpoint: String,
    pub max_tokens: u32,
    /// How much the model thinks; empty = the provider's default.
    pub effort: super::Effort,
    /// Pay for faster processing (OpenAI priority, Anthropic fast mode).
    pub priority: bool,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            provider: ProviderKind::Demo,
            model: String::new(),
            endpoint: String::new(),
            max_tokens: 1024,
            effort: super::Effort::Default,
            priority: false,
        }
    }
}

impl ModelConfig {
    /// The speed settings for the provider.
    pub fn tuning(&self) -> super::Tuning {
        super::Tuning {
            effort: self.effort,
            priority: self.priority,
        }
    }

    /// The model id to use.
    pub fn model_id(&self) -> &str {
        if self.model.is_empty() {
            self.provider.default_model()
        } else {
            &self.model
        }
    }
}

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
        Self {
            mode: VoiceMode::Pipeline,
            speak_replies: true,
            stream_replies: true,
            narrate: true,
            whisper_bin: "whisper-cli".into(),
            whisper_model: "~/.local/share/cclinux/models/ggml-base.en.bin".into(),
            piper_bin: "piper".into(),
            piper_voice: "~/.local/share/cclinux/voices/en_US-lessac-medium.onnx".into(),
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

/// When to ask before an input action.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfirmPolicy {
    /// Ask before every click, key and keystroke.
    #[default]
    Every,
    /// Act freely, but pause with a cancellable countdown before steps that are hard
    /// to undo (send, delete, buy, submit, …).
    Risky,
    /// Never ask. Stop with the Stop button or by pressing Esc twice.
    Never,
}

/// Desktop control and safety.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlConfig {
    /// Attach a screenshot to requests.
    pub screen_context: bool,
    /// Allow click/scroll/type/key. Off by default.
    pub allow_actions: bool,
    /// Legacy switch: `true` = `confirm = "every"`, `false` = `"never"`. Used only
    /// when `confirm` is not set.
    pub confirm_each_step: bool,
    /// When to ask before input actions. Overrides `confirm_each_step`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<ConfirmPolicy>,
    /// Seconds a risky step waits for you to cancel before it runs.
    pub review_seconds: u32,
    pub pace: Pace,
    /// Maximum model steps per turn.
    pub max_steps: usize,
    /// Longest side of the screenshot sent to the model, in pixels.
    pub screenshot_max_side: u32,
    pub jpeg_quality: u8,
}

impl Default for ControlConfig {
    fn default() -> Self {
        Self {
            screen_context: false,
            allow_actions: false,
            confirm_each_step: true,
            confirm: None,
            review_seconds: 3,
            pace: Pace::Standard,
            max_steps: 20,
            screenshot_max_side: 1568,
            jpeg_quality: 80,
        }
    }
}

impl ControlConfig {
    /// The effective confirmation policy.
    pub fn confirm_policy(&self) -> ConfirmPolicy {
        self.confirm.unwrap_or(if self.confirm_each_step {
            ConfirmPolicy::Every
        } else {
            ConfirmPolicy::Never
        })
    }
}

/// Interface settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// Show the tray icon.
    pub tray: bool,
    /// Preferred global shortcut, in GTK accelerator syntax (the portal may let the user change it).
    pub hotkey: String,
    /// Where tools save files; empty = `~/Pictures/cclinux`.
    pub output_dir: String,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            tray: true,
            hotkey: "<Super><Alt>space".into(),
            output_dir: String::new(),
        }
    }
}

/// Background tasks on the back desk, a hidden GNOME desktop with its own screen,
/// pointer and keyboard. They also need `screen_context` and `allow_actions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundConfig {
    /// Run "in the background …" / "meanwhile …" requests on the back desk.
    pub enabled: bool,
    /// Size of the back desk's virtual monitor.
    pub width: u32,
    pub height: u32,
    /// Stop the back desk after this many minutes without a task.
    pub idle_minutes: u32,
    /// Say the result aloud when a background task finishes.
    pub announce: bool,
}

impl Default for BackgroundConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            width: 1920,
            height: 1080,
            idle_minutes: 10,
            announce: true,
        }
    }
}

/// What the assistant remembers about you, kept in `~/.local/share/cclinux/memory`.
/// Remembered text that goes into a prompt reaches the model provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryConfig {
    /// Use what is remembered, and count what the assistant opens for you.
    pub enabled: bool,
    /// Learn lasting facts, preferences and routines from what you say (one short
    /// extra model call when something sounds worth keeping).
    pub learn: bool,
    /// Also use GNOME's list of recent files to know what you work with.
    pub gnome_recents: bool,
    /// Most characters of memory in every prompt. The prompt is sent on every step.
    pub core_chars: usize,
    /// Most characters added to a request that they fit.
    pub match_chars: usize,
    /// A cheaper model of the same provider for learning; empty = the main model.
    pub learn_model: String,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            learn: false,
            gnome_recents: false,
            core_chars: 1500,
            match_chars: 1000,
            learn_model: String::new(),
        }
    }
}

/// Reminders and scheduled background tasks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleConfig {
    pub enabled: bool,
    /// Something due longer ago than this was missed (the computer was off or asleep).
    pub missed_after_minutes: u32,
    /// What the Snooze button adds.
    pub snooze_minutes: u32,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            missed_after_minutes: 5,
            snooze_minutes: 10,
        }
    }
}

/// Root configuration.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub model: ModelConfig,
    pub voice: VoiceConfig,
    pub control: ControlConfig,
    pub ui: UiConfig,
    pub background: BackgroundConfig,
    pub memory: MemoryConfig,
    pub schedule: ScheduleConfig,
    pub image: super::ImageConfig,
    pub privacy: super::PrivacyConfig,
}

/// `path` with the home folder written as `~`.
pub fn collapse_home(path: &std::path::Path, home: &std::path::Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Expand a leading `~/` using `$HOME`.
pub fn expand_home(path: &str) -> std::path::PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => std::path::PathBuf::from(home).join(rest),
        _ => std::path::PathBuf::from(path),
    }
}
