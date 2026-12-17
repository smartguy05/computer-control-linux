//! Bringing windows forward. GNOME's focus-stealing prevention stops an app the user
//! asked for from raising itself when it is already running (it shows "… is ready"
//! instead); the overlay extension runs inside the shell, so it may raise it.

use super::overlay::OverlayProxy;

/// How long after a launch or open a window asking for attention is raised.
pub const FOCUS_MS: u32 = 6000;

async fn proxy() -> Option<OverlayProxy<'static>> {
    let conn = zbus::Connection::session().await.ok()?;
    OverlayProxy::new(&conn).await.ok()
}

/// Raise the app's window if it is running. `None` when the extension is missing
/// or too old to do it; `Some(false)` when the app has no window yet.
pub async fn activate_app(desktop_id: &str) -> Option<bool> {
    match proxy().await?.activate_app(desktop_id).await {
        Ok(raised) => Some(raised),
        Err(e) => {
            tracing::debug!("overlay cannot activate apps: {e}");
            None
        }
    }
}

/// Ask the shell to bring forward whatever window appears for the next request.
/// Returns false when the extension cannot do it.
pub async fn focus_next() -> bool {
    match proxy().await {
        Some(p) => p.focus_next(FOCUS_MS).await.is_ok(),
        None => false,
    }
}
