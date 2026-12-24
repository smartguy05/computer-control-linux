//! Keeping the overlay connected while its extension comes and goes: GNOME turns
//! extensions off on the lock screen, loads them after us at login, and starts
//! them again with the shell.

use cc_assistant::OverlayLink;
use cc_assistant::overlay::Connected;
use std::future::Future;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

/// Between tries while the extension's name is there but it does not answer.
#[cfg_attr(not(test), expect(dead_code, reason = "not implemented yet"))]
pub(crate) const AGAIN: Duration = Duration::from_secs(3);

/// Connect `link` with `connect` each time the extension's name gets an owner
/// (`owners`: `cc_desktop::shell::watch`), also a new one in place of the last,
/// and let it go as the name does. One that is there but does not answer is
/// tried again every [`AGAIN`] while its name has an owner; with no owner
/// nothing is tried at all. Returns as `owners` ends.
#[cfg_attr(not(test), expect(dead_code, reason = "not implemented yet"))]
pub(crate) async fn keep_connected<F, Fut>(
    owners: UnboundedReceiver<bool>,
    link: OverlayLink,
    connect: F,
) where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<Connected>>,
{
    let _ = (owners, link, connect);
    todo!("connect as the name appears")
}

#[cfg(test)]
#[path = "keep_tests.rs"]
mod tests;
