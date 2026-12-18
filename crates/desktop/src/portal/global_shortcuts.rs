//! GlobalShortcuts portal: a system-wide hotkey without root or X11 grabs.

use super::err;
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use cc_core::{Result, retry};
use futures_util::StreamExt;
use tokio::sync::mpsc;

const PORTAL_TRIES: u32 = 4;
const PORTAL_PAUSE: std::time::Duration = std::time::Duration::from_secs(20);

/// Shortcut ids we register.
pub const TOGGLE: &str = "toggle";
pub const STOP: &str = "stop";

/// Bind shortcuts and forward activations (by id) to the returned channel.
/// GNOME shows a dialog where the user confirms or changes the keys.
pub async fn listen(toggle_trigger: &str) -> Result<mpsc::UnboundedReceiver<String>> {
    // Right after login the portal service can take minutes to come up.
    let portal = retry::until_ok(PORTAL_TRIES, PORTAL_PAUSE, GlobalShortcuts::new)
        .await
        .map_err(|e| err("GlobalShortcuts portal unavailable", e))?;
    let session = portal
        .create_session(Default::default())
        .await
        .map_err(|e| err("shortcut session", e))?;
    let shortcuts = [
        NewShortcut::new(TOGGLE, "Show or hide the assistant / push to talk")
            .preferred_trigger(toggle_trigger),
        NewShortcut::new(STOP, "Stop the assistant").preferred_trigger("<Super><Alt>Escape"),
    ];
    portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await
        .map_err(|e| err("bind shortcuts", e))?
        .response()
        .map_err(|e| err("shortcuts were not allowed", e))?;
    let mut activated = portal
        .receive_activated()
        .await
        .map_err(|e| err("shortcut signal", e))?;
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        // Keep the session alive for as long as we listen.
        let _session = session;
        let _portal = portal;
        while let Some(a) = activated.next().await {
            if tx.send(a.shortcut_id().to_string()).is_err() {
                break;
            }
        }
    });
    Ok(rx)
}
