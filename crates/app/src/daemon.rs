//! The long-running assistant: GTK on the main thread, everything else on Tokio.
//!
//! ```text
//!  tray / panel / overlay ──UiCommand──┐
//!  IPC socket / GlobalShortcuts ──Request──► cc_assistant::session::run ──UiEvent──► overlay, panel
//! ```
//!
//! This file keeps what is Linux's own: the runtime and channels, the portal app
//! id, connecting to the GNOME Shell overlay, the Unix-socket IPC, the
//! GlobalShortcuts portal, the tray and the GTK main loop. The session
//! (`cc_assistant::session`) makes every decision about turns, approvals, voice,
//! memory and the schedule.

use crate::doctor::running::Status;
use crate::ipc::{self, Request};
use crate::overlay;
use cc_assistant::session::{self, Channels, Shell};
use cc_assistant::settings::Activity;
use cc_assistant::{OverlayLink, Parts};
use cc_core::config::Config;
use cc_desktop::shell::overlay::Overlay;
use cc_ui::{StopSource, UiCommand, UiEvent};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// How long to wait at startup for an installed overlay extension.
const OVERLAY_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// How the assistant ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Quit,
    /// Saved settings need a restart: the caller starts the program again.
    Restart,
}

/// Run the assistant. `_lock` is the instance lock, held until it returns.
pub fn run(cfg: Config, show: bool, _lock: crate::instance::Lock) -> anyhow::Result<Exit> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    // Everything sends UI events to `ui_tx`; the overlay bridge forwards them to the
    // GNOME Shell overlay (if installed) and the GTK panel.
    let (ui_tx, tap_rx) = async_channel::unbounded::<UiEvent>();
    let (bridge_tx, bridge_rx) = async_channel::unbounded::<UiEvent>();
    // Every event, also those only the overlay shows (cards), tells the
    // settings window what the assistant is doing.
    let activity: Arc<Mutex<Activity>> = Arc::default();
    rt.spawn(follow(tap_rx, bridge_tx, activity.clone()));
    let (panel_tx, ui_rx) = async_channel::unbounded::<UiEvent>();
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<UiCommand>();
    let (req_tx, req_rx) = mpsc::unbounded_channel::<Request>();
    // The overlay comes and goes with the shell's extensions, the tray icon
    // with its host; both are told by `status` (`cclinux doctor`).
    let link = OverlayLink::default();
    let tray_shown: Arc<AtomicBool> = Arc::default();
    let (seen, shown) = (link.clone(), tray_shown.clone());
    let status = move || Status {
        overlay: seen.current().is_some(),
        tray: shown.load(Ordering::SeqCst),
    };
    let socket = rt.block_on(ipc::serve(req_tx.clone(), status))?;
    // Before any portal request (GlobalShortcuts needs an app id). At login the portal
    // may still be starting; the login scope gives the id then anyway.
    rt.block_on(async {
        let wait = std::time::Duration::from_secs(5);
        if tokio::time::timeout(wait, cc_desktop::portal::register_app())
            .await
            .is_err()
        {
            tracing::info!("portals: app id registration timed out");
        }
    });
    // Before the overlay: the extension clears the pill when this name goes.
    let _presence = rt.block_on(cc_desktop::shell::presence::claim());
    rt.spawn(overlay::run(link.clone(), cmd_tx.clone()));
    rt.spawn(cc_assistant::overlay::forward_linked(
        link.clone(),
        bridge_rx,
        panel_tx,
        Overlay::installed(),
    ));
    // At login we start in the same second as the shell, before it has loaded its
    // extensions, so an installed overlay is given time to appear. One that comes
    // later (the screen was locked) is used from then on.
    let overlay_there =
        Overlay::installed() && rt.block_on(overlay::there_within(&link, OVERLAY_WAIT));
    // With the overlay, the panel is an optional history window (tray › Show).
    let show = show && !overlay_there;
    let host = crate::host::build(&cfg)?;
    // The settings window hides the app's own windows from the model while open.
    let settings =
        crate::settings::host(Some(host.privacy.clone()), Some(cmd_tx.clone()), activity)?;
    // He is told when a download or copy is really done.
    let folders = cc_assistant::TransferHost::new(Arc::new(cc_desktop::folders::Folders));
    let mut parts = Parts::new(&cfg, host)?.with_transfers(folders);
    tracing::info!("model: {}", parts.model.name());
    parts.about = crate::cli::report::about();
    // Only with problem reports on: did the last run crash?
    let marker = cfg.report.enabled.then(crash_marker).flatten();
    parts.crashed = marker.as_ref().is_some_and(|(_, crashed)| *crashed);
    if cfg.ui.tray {
        // Not awaited: at login the tray host may take a while to appear.
        rt.spawn(cc_ui::tray::spawn(cmd_tx.clone(), tray_shown));
    }
    rt.spawn(hotkeys(
        cfg.ui.hotkey.clone(),
        cfg.ui.stop_hotkey.clone(),
        req_tx,
    ));
    let shell = Shell {
        link: Some(link),
        // The session uses it only when the overlay cannot show cards.
        notifier: Some(Arc::new(crate::notify::NotifySend)),
        ..Shell::default()
    };
    let channels = Channels {
        ui: ui_tx,
        commands: cmd_tx.clone(),
        command_rx: cmd_rx,
        requests: req_rx,
    };
    let restart = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let restarting = restart.clone();
    rt.spawn(async move {
        // A restart for new settings ends the UI too; the program starts again.
        if let session::Ended::Restart(channels) =
            session::run_restartable(cfg, parts, shell, channels).await
        {
            restarting.store(true, std::sync::atomic::Ordering::SeqCst);
            channels.ui.close();
        }
    });
    let _ = cc_ui::run(ui_rx, cmd_tx, show, settings);
    socket.remove();
    rt.shutdown_timeout(std::time::Duration::from_secs(1));
    if let Some((marker, _)) = marker {
        marker.end();
    }
    Ok(if restart.load(std::sync::atomic::Ordering::SeqCst) {
        Exit::Restart
    } else {
        Exit::Quit
    })
}

/// Pass every UI event on, noting what the assistant is doing. Ends (and
/// closes the way on) when the session closes its channel.
async fn follow(
    events: async_channel::Receiver<UiEvent>,
    on: async_channel::Sender<UiEvent>,
    activity: Arc<Mutex<Activity>>,
) {
    while let Ok(event) = events.recv().await {
        if let Ok(mut a) = activity.lock() {
            a.observe(&event);
        }
        if on.send(event).await.is_err() {
            break;
        }
    }
    on.close();
}

/// Mark this run as running (and as panicked from the panic hook), and say
/// whether the last one crashed. A power loss or kill is only logged: see
/// `cc_core::report::marker`.
fn crash_marker() -> Option<(Arc<cc_core::report::RunMarker>, bool)> {
    use cc_core::report::{LastRun, RunMarker};
    let path = cc_core::config::data_dir().ok()?.join("run-marker");
    let (marker, last) = RunMarker::begin(&path);
    match last {
        LastRun::Crashed => tracing::warn!("the last run crashed"),
        LastRun::Unclean => {
            tracing::info!("the last run did not exit cleanly (power off or killed?)")
        }
        LastRun::Clean => {}
    }
    let marker = Arc::new(marker);
    let hook_marker = marker.clone();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        hook_marker.panicked();
        previous(info);
    }));
    Some((marker, last == LastRun::Crashed))
}

/// What the global shortcut `id` asks for.
fn pressed(id: &str) -> Request {
    if id == cc_desktop::portal::global_shortcuts::STOP {
        Request::Command(UiCommand::StopFrom(StopSource::Shortcut))
    } else {
        Request::TalkKey
    }
}

/// Global shortcut (GNOME 48+); falls back to `cclinux toggle` bound in GNOME settings.
async fn hotkeys(hotkey: String, stop: String, requests: mpsc::UnboundedSender<Request>) {
    use cc_desktop::portal::global_shortcuts;
    match global_shortcuts::listen(&hotkey, &stop).await {
        Ok(mut rx) => {
            tracing::info!(
                "global shortcut ready (talk: {hotkey}, stop: {})",
                global_shortcuts::stop_trigger(&stop)
            );
            while let Some(id) = rx.recv().await {
                let _ = requests.send(pressed(&id));
            }
        }
        Err(e) => tracing::info!(
            "global shortcut unavailable ({e}); bind `cclinux toggle` in GNOME Settings › Keyboard"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_desktop::portal::global_shortcuts::{STOP, TOGGLE};

    #[test]
    fn the_stop_shortcut_says_where_it_came_from() {
        let stop = UiCommand::StopFrom(StopSource::Shortcut);
        assert_eq!(pressed(STOP), Request::Command(stop));
        assert_eq!(pressed(TOGGLE), Request::TalkKey);
    }
}
