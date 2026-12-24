//! Keeping the overlay connected while its extension comes and goes: GNOME turns
//! extensions off on the lock screen, loads them after us at login, and starts
//! them again with the shell.

use cc_assistant::OverlayLink;
use cc_assistant::overlay::Connected;
use std::future::Future;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

/// Between tries while the extension's name is there but it does not answer.
pub(crate) const AGAIN: Duration = Duration::from_secs(3);

/// Connect `link` with `connect` each time the extension's name gets an owner
/// (`owners`: `cc_desktop::shell::watch`), also a new one in place of the last,
/// and let it go as the name does. One that is there but does not answer is
/// tried again every [`AGAIN`] while its name has an owner; with no owner
/// nothing is tried at all. Returns as `owners` ends.
pub(crate) async fn keep_connected<F, Fut>(
    mut owners: UnboundedReceiver<bool>,
    link: OverlayLink,
    mut connect: F,
) where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<Connected>>,
{
    // Its name has an owner that did not answer yet.
    let mut waiting = false;
    loop {
        let told = if waiting {
            match tokio::time::timeout(AGAIN, owners.recv()).await {
                Ok(told) => told,
                Err(_) => Some(true),
            }
        } else {
            owners.recv().await
        };
        let Some(owned) = told else { return };
        let there = if owned { connect().await } else { None };
        waiting = owned && there.is_none();
        match there {
            Some((sink, caps)) => link.connect(sink, caps),
            None if link.current().is_some() => link.disconnect(),
            None => {}
        }
    }
}

#[cfg(test)]
#[path = "keep_tests.rs"]
mod tests;
