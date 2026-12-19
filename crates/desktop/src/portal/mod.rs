//! XDG desktop portal wrappers.

pub mod global_shortcuts;
pub mod remote_desktop;
pub mod screenshot;
pub mod tokens;

/// Turn an ashpd error into a user-facing desktop error.
pub(crate) fn err(context: &str, e: impl std::fmt::Display) -> cc_core::CoreError {
    cc_core::CoreError::Desktop(format!("{context}: {e}"))
}

/// The app ID the portals know the assistant by (its `.desktop` file).
pub const APP_ID: &str = "dev.cclinux.Assistant";

/// Tell xdg-desktop-portal which app this process is. Started at login the
/// daemon runs in an `app-…-dev.cclinux.Assistant-….scope` and the portal reads the
/// ID from that; started from a terminal it has none, and GlobalShortcuts refuses
/// with "An app id is required". Call before any other portal request: the
/// registration belongs to ashpd's shared D-Bus connection. Never fails the caller.
pub async fn register_app() {
    let id = match ashpd::AppID::try_from(APP_ID) {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!("portal app id {APP_ID}: {e}");
            return;
        }
    };
    match ashpd::register_host_app(id).await {
        Ok(()) => tracing::info!("portals: registered as {APP_ID}"),
        // Already known (from the login scope), or an older portal without the
        // Registry interface: both are fine.
        Err(e) => tracing::info!("portals: app id not registered ({e})"),
    }
}
