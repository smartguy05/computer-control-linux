//! Whether something on the session bus is there: the overlay extension and the
//! tray host come and go with GNOME's extensions (off on the lock screen, not
//! yet loaded at login, gone while the shell restarts).

use cc_core::Result;
use tokio::sync::mpsc;

/// Told whether `name` has an owner: first as it is now, then at each change
/// (`NameOwnerChanged`, no polling). `true` again without a `false` between: a
/// new owner took it over. Ends with the connection, or once nobody listens.
pub async fn owners(
    conn: &zbus::Connection,
    name: &'static str,
) -> Result<mpsc::UnboundedReceiver<bool>> {
    todo!("watch {name} on {conn:?}")
}
