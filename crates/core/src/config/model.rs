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

    /// A stronger model to retry a request with after it ran out of steps, if the
    /// provider has one; otherwise the retry uses the same model, thinking harder.
    pub fn default_strong_model(self) -> Option<&'static str> {
        match self {
            Self::Anthropic => Some("claude-opus-5-5"),
            Self::OpenAi | Self::Gemini | Self::Demo => None,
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
    /// The model offered for a retry after a request ran out of steps. Empty means
    /// [`ProviderKind::default_strong_model`] (else the same model); "off" turns
    /// the offer off.
    pub escalate_model: String,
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
            escalate_model: String::new(),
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

    /// The settings for a retry on a stronger model: the escalation model (if
    /// any) thinking hard. `None` when the offer is off or for the demo model.
    pub fn escalation(&self) -> Option<ModelConfig> {
        let choice = self.escalate_model.trim();
        if choice.eq_ignore_ascii_case("off") || self.provider == ProviderKind::Demo {
            return None;
        }
        let mut strong = self.clone();
        if !choice.is_empty() {
            strong.model = choice.to_string();
        } else if let Some(id) = self.provider.default_strong_model() {
            strong.model = id.to_string();
        }
        strong.effort = super::Effort::High;
        Some(strong)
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

/// How the user answers a step that needs approval.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApproveBy {
    /// A card on screen (today's behaviour).
    #[default]
    Card,
    /// The question is asked aloud and answered by voice.
    Voice,
    /// Both at once: the first answer wins.
    Both,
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
    /// How approvals are answered: card, voice or both.
    pub approve_by: ApproveBy,
    /// How long to listen for a spoken answer, in milliseconds.
    pub approve_window_ms: u64,
    /// How often an unclear spoken answer is asked again before it counts as no.
    pub approve_retries: u32,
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
            approve_by: ApproveBy::Card,
            approve_window_ms: 15_000,
            approve_retries: 2,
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

/// Background tasks on the back desk, a hidden GNOME desktop with its own screen,
/// pointer and keyboard. They also need `screen_context` and `allow_actions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundConfig {
    /// Run "in the background …" / "meanwhile …" requests on the back desk.
    pub enabled: bool,
    /// Let the assistant choose the back desk by itself for finding, downloading
    /// and looking things up when nothing about it is open in view. Off: only
    /// when the user's words ask for the background.
    pub by_context: bool,
    /// Size of the back desk's virtual monitor.
    pub width: u32,
    pub height: u32,
    /// Stop the back desk after this many minutes without a task.
    pub idle_minutes: u32,
    /// Say the result aloud when a background task finishes.
    pub announce: bool,
    /// Tell him when a download or copy he asked for is really done, on his
    /// own screen too: aloud (with `announce`) and in a notification.
    pub tell_when_done: bool,
    /// A download or copy that has not grown for this many minutes stopped.
    pub stall_minutes: u32,
}

impl Default for BackgroundConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            by_context: true,
            width: 1920,
            height: 1080,
            idle_minutes: 10,
            announce: true,
            tell_when_done: true,
            stall_minutes: 5,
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
    /// A set of defaults for keys the file does not set (`profile = "eyes_free"`).
    /// Off by default; see [`super::Profile`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<super::Profile>,
    pub model: ModelConfig,
    pub voice: super::VoiceConfig,
    pub control: ControlConfig,
    pub ui: super::UiConfig,
    pub background: BackgroundConfig,
    pub memory: MemoryConfig,
    pub schedule: ScheduleConfig,
    pub image: super::ImageConfig,
    pub privacy: super::PrivacyConfig,
    pub report: super::ReportConfig,
    /// What reading the file found worth telling the user (a `profile` key
    /// inside a table, which does nothing). Not a setting: never written.
    #[serde(skip)]
    pub warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn openai() -> ModelConfig {
        ModelConfig {
            provider: ProviderKind::OpenAi,
            ..Default::default()
        }
    }

    #[test]
    fn a_retry_thinks_harder_on_the_strong_model() {
        let strong = ModelConfig {
            provider: ProviderKind::Anthropic,
            ..Default::default()
        }
        .escalation()
        .unwrap();
        assert_eq!(strong.model_id(), "claude-opus-5-5");
        assert_eq!(strong.effort, super::super::Effort::High);
        // No bigger model known: the same one, thinking harder.
        let same = openai().escalation().unwrap();
        assert_eq!(same.model_id(), ProviderKind::OpenAi.default_model());
        assert_eq!(same.effort, super::super::Effort::High);
    }

    #[test]
    fn the_retry_model_can_be_chosen_or_turned_off() {
        let mut c = openai();
        c.escalate_model = "my-big-model".into();
        assert_eq!(c.escalation().unwrap().model_id(), "my-big-model");
        c.escalate_model = "off".into();
        assert!(c.escalation().is_none());
        assert!(ModelConfig::default().escalation().is_none(), "demo");
    }
}
