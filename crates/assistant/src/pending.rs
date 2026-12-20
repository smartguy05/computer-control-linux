//! TEMPORARY (red phase of C5): signatures of what moves here from `crates/app`,
//! so the tests that pin the new seams compile. Each item is replaced by the
//! moved module (`wiring.rs`, `background/`) and this file is deleted; nothing
//! here is meant to survive the phase.

use crate::UiEvent;
use crate::host::{BackHost, Host, Notifier};
use crate::secrets::Secrets;
use cc_core::config::Config;
use cc_core::memory::Memory;
use cc_core::schedule::Schedule;
use cc_core::session::{Agent, AgentSettings, Confirmer, ToolBox};
use cc_core::traits::{AppLauncher, ChatModel, Desktop};
use cc_tools::handoff::HandOffSink;
use std::path::PathBuf;
use std::sync::Arc;

/// Shared, reusable pieces (one desktop connection for all assistants).
#[derive(Clone)]
pub struct Parts {
    pub model: Arc<dyn ChatModel>,
    pub desktop: Option<Arc<dyn Desktop>>,
    pub tools: ToolBox,
    pub settings: AgentSettings,
    /// The back desk, when background tasks can run (see [`back_desk_wanted`]).
    pub back: Option<BackHost>,
    pub memory: Option<Arc<Memory>>,
    pub schedule: Option<Arc<Schedule>>,
    pub privacy: Arc<cc_core::privacy::Policy>,
    /// Where API keys come from (the voice and the memory learner need them too).
    pub secrets: Arc<dyn Secrets>,
}

impl Parts {
    /// The model, tools and settings from `cfg`, on the platform pieces in `host`.
    pub fn new(cfg: &Config, host: Host) -> cc_core::Result<Self> {
        let _ = (cfg, host);
        todo!("C5: move Parts from crates/app/src/wiring.rs")
    }

    /// A fresh assistant using `confirmer` for input approval.
    pub fn agent(&self, confirmer: Arc<dyn Confirmer>) -> Agent {
        let _ = confirmer;
        todo!("C5: move Parts::agent")
    }

    /// A fresh background agent on the back desk (`None` without one).
    pub fn background_agent(
        &self,
        confirmer: Arc<dyn Confirmer>,
        sink: HandOffSink,
    ) -> Option<Agent> {
        let _ = (confirmer, sink);
        todo!("C5: move Parts::background_agent")
    }
}

/// Background tasks need the back desk to be enabled, a desktop (a Wayland
/// session on `cclinux`), screen context, actions and a vision model.
pub fn back_desk_wanted(cfg: &Config, desktop: bool, vision: bool) -> bool {
    let _ = (cfg, desktop, vision);
    todo!("C5: move back_desk_wanted")
}

/// `<app> ask`: one request in the terminal. Progress goes to stderr, the answer
/// to stdout.
pub async fn ask_once(cfg: Config, parts: Parts, text: &str) -> cc_core::Result<()> {
    let _ = (cfg, parts, text);
    todo!("C5: move ask_once")
}

/// Background tasks from the daemon's side (see `crates/app/src/background/`).
pub struct Hub {
    _pending: (),
}

impl Hub {
    /// `launcher` opens "show me" pages on the user's own screen; `notifier`
    /// carries hand-offs when the overlay has no cards (`cards` false).
    pub fn new(
        back: BackHost,
        launcher: Arc<dyn AppLauncher>,
        notifier: Option<Arc<dyn Notifier>>,
        ui: async_channel::Sender<UiEvent>,
        output_dir: PathBuf,
        cards: bool,
    ) -> Arc<Self> {
        let _ = (back, launcher, notifier, ui, output_dir, cards);
        todo!("C5: move background/ here")
    }

    /// For the `hand_off` tool: runs before the task's reply is sent.
    pub fn sink(self: &Arc<Self>) -> HandOffSink {
        todo!("C5: move Hub::sink")
    }

    /// A hand-off card's button.
    pub async fn card(self: &Arc<Self>, id: u64, button: &str) {
        let _ = (id, button);
        todo!("C5: move Hub::card")
    }
}
