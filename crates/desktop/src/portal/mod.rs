//! XDG desktop portal wrappers.

pub mod global_shortcuts;
pub mod remote_desktop;
pub mod screenshot;
pub mod tokens;

/// Turn an ashpd error into a user-facing desktop error.
pub(crate) fn err(context: &str, e: impl std::fmt::Display) -> cc_core::CoreError {
    cc_core::CoreError::Desktop(format!("{context}: {e}"))
}
