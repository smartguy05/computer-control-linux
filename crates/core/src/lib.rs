//! cc-core: platform-free logic for computer-control-linux.
//!
//! This crate owns the action model the LLM emits, the agent turn loop, parallel
//! worker coordination, prompt construction, configuration, and the *traits* that
//! platform crates (providers, desktop, audio, tools) implement. It performs no
//! network, audio, or desktop I/O itself, so everything here is unit-testable
//! with the mocks in [`testing`].

pub mod action;
pub mod app;
pub mod app_match;
pub mod config;
pub mod error;
pub mod event;
pub mod home;
pub mod memory;
pub mod privacy;
pub mod prompt;
pub mod report;
pub mod retry;
pub mod schedule;
pub mod screen_block;
pub mod session;
pub mod settings;
pub mod spoken;
pub mod store_file;
pub mod testing;
pub mod timing;
pub mod traits;
pub mod transfer;
pub mod uri;
pub mod workers;

pub use action::{Action, ActionKind, Pace};
pub use error::{CoreError, Result};
pub use event::{AgentEvent, StepPlan};
pub use screen_block::ScreenBlock;
