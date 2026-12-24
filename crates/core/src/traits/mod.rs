//! Traits implemented by the platform crates. `cc-core` depends only on these.

pub mod backdesk;
pub mod context;
pub mod desktop;
pub mod embed;
pub mod files;
pub mod folders;
pub mod issues;
pub mod judge;
pub mod launcher;
pub mod model;
pub mod rate;
pub mod realtime;
pub mod tool;
pub mod voice;

pub use backdesk::{BackDesk, is_page_file};
pub use context::{ContextParts, TurnContext};
pub use desktop::{AppInfo, Desktop, MonitorInfo, Screenshot};
pub use embed::Embedder;
pub use files::FileIndex;
pub use folders::{FileEvent, FolderWatch, FolderWatcher, Seen};
pub use issues::{IssueRef, IssueTracker, NewIssue, SendFailure};
pub use judge::Judge;
pub use launcher::{AppEntry, AppLauncher};
pub use model::{ChatModel, ChatTurn, ImagePart, Role, StepRequest};
pub use rate::{RATE_RANGE, SpeechRate};
pub use realtime::{RealtimeConfig, RealtimeEvent, RealtimeModel, RealtimeSession};
pub use tool::{Confirm, Tool, ToolOutput};
pub use voice::{AudioClip, SpeechToText, TextToSpeech};
