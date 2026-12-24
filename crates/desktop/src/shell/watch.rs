//! Whether something on the session bus is there: the overlay extension and the
//! tray host come and go with GNOME's extensions (off on the lock screen, not
//! yet loaded at login, gone while the shell restarts).

use cc_core::{CoreError, Result};
use futures_util::StreamExt;
use tokio::sync::mpsc;
use zbus::fdo::DBusProxy;
use zbus::names::BusName;

/// Told whether `name` has an owner: first as it is now, then at each change
/// (`NameOwnerChanged`, no polling). `true` again without a `false` between: a
/// new owner took it over. Ends with the connection, or once nobody listens.
pub async fn owners(
    conn: &zbus::Connection,
    name: &'static str,
) -> Result<mpsc::UnboundedReceiver<bool>> {
    let err = |e: &dyn std::fmt::Display| CoreError::Desktop(format!("watching {name}: {e}"));
    let bus = DBusProxy::new(conn).await.map_err(|e| err(&e))?;
    // Before asking how it is now, so no change in between is missed.
    let mut changes = bus
        .receive_name_owner_changed_with_args(&[(0, name)])
        .await
        .map_err(|e| err(&e))?;
    let asked = BusName::try_from(name).map_err(|e| err(&e))?;
    let now = bus.name_has_owner(asked).await.map_err(|e| err(&e))?;
    let (tx, rx) = mpsc::unbounded_channel();
    let _ = tx.send(now);
    // Kept open as long as it is watched.
    let conn = conn.clone();
    tokio::spawn(async move {
        let _conn = conn;
        loop {
            let change = tokio::select! {
                change = changes.next() => change,
                () = tx.closed() => break,
            };
            let Some(change) = change else { break };
            let Ok(args) = change.args() else { continue };
            if tx.send(args.new_owner.is_some()).is_err() {
                break;
            }
        }
    });
    Ok(rx)
}
