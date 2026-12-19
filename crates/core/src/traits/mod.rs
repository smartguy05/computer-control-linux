//! Traits implemented by the platform crates. `cc-core` depends only on these.

pub mod context;
pub mod desktop;
pub mod embed;
pub mod judge;
pub mod model;
pub mod realtime;
pub mod tool;
pub mod voice;

pub use context::{ContextParts, TurnContext};
pub use desktop::{AppInfo, Desktop, MonitorInfo, Screenshot};
pub use embed::Embedder;
pub use judge::Judge;
pub use model::{ChatModel, ChatTurn, ImagePart, Role, StepRequest};
pub use realtime::{RealtimeConfig, RealtimeEvent, RealtimeModel, RealtimeSession};
pub use tool::{Tool, ToolOutput};
pub use voice::{AudioClip, SpeechToText, TextToSpeech};
