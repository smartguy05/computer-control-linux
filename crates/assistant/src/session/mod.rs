//! The running assistant, as every OS binary uses it: the Coordinator and its
//! agents, background tasks (the hub), reminders, voice and memory learning,
//! the spoken shortcuts ("yes" to a waiting background step, "show me", "stop
//! the background task"), the fan-out of agent events to the narrator, the turn
//! log, the voice and the UI, and the loop that carries out [`UiCommand`]s.
//!
//! The binary keeps what is its own: the Tokio runtime and the channels, the UI
//! toolkit's main loop, the tray, its IPC server and global shortcuts (which
//! send [`Request`]s), and connecting to its overlay ([`Shell`]). Then it calls
//! [`run`].

use crate::{Notifier, OverlayCaps, OverlaySink, Parts, UiCommand, UiEvent};
use cc_core::config::Config;
use std::sync::Arc;
use tokio::sync::mpsc;

/// What reaches the assistant from outside its own windows: the binary's IPC
/// (`<app> toggle|talk|stop|show|quit|ask …`) and its global shortcuts.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Show the panel, or hide it if it is focused (`<app> toggle`).
    Toggle,
    /// The talk shortcut was pressed: listen when voice is on; otherwise open
    /// the overlay's text box, or show or hide the panel without an overlay.
    TalkKey,
    /// Anything the panel could send too (`talk`, `stop`, `show`, `quit`,
    /// `ask …`, the stop shortcut).
    Command(UiCommand),
}

/// The binary's on-screen surfaces beyond the UI event channel.
#[derive(Clone, Default)]
pub struct Shell {
    /// The overlay, when one is connected (`cclinux`: the GNOME Shell
    /// extension over D-Bus). The talk shortcut opens its text box.
    pub overlay: Option<Arc<dyn OverlaySink>>,
    /// What that overlay can show. Without cards, hand-offs and reminders go
    /// to `notifier`.
    pub caps: OverlayCaps,
    /// Desktop notifications with buttons, used only when the overlay cannot
    /// show cards.
    pub notifier: Option<Arc<dyn Notifier>>,
}

/// The session's ends of the binary's channels.
pub struct Channels {
    /// Everything the user sees goes here (the binary forwards it to its
    /// overlay and panel). Closed when the session quits.
    pub ui: async_channel::Sender<UiEvent>,
    /// A sender into `command_rx`: spoken shortcuts become commands too.
    pub commands: mpsc::UnboundedSender<UiCommand>,
    /// Commands from the panel, tray and overlay.
    pub command_rx: mpsc::UnboundedReceiver<UiCommand>,
    /// Requests from IPC and global shortcuts.
    pub requests: mpsc::UnboundedReceiver<Request>,
}

/// Run the assistant on `parts` until [`UiCommand::Quit`], which stops the
/// agents, the back desk and the voice and closes `channels.ui`.
pub async fn run(cfg: Config, parts: Parts, shell: Shell, channels: Channels) {
    let _ = (cfg, parts, shell, channels);
    todo!("move daemon::background here")
}
