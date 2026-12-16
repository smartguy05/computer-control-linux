//! Traits implemented by the platform crates. `cc-core` depends only on these.

pub mod desktop;
pub mod model;
pub mod realtime;
pub mod tool;
pub mod voice;

pub use desktop::{AppInfo, Desktop, Screenshot};
pub use model::{ChatModel, ChatTurn, ImagePart, Role, StepRequest};
pub use realtime::{RealtimeConfig, RealtimeEvent, RealtimeModel, RealtimeSession};
pub use tool::{Tool, ToolOutput};
pub use voice::{AudioClip, SpeechToText, TextToSpeech};
