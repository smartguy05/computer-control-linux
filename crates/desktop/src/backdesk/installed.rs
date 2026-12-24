//! Whether what the back desk needs is installed.

use super::browser;
use std::path::PathBuf;

/// The programs the back desk's shell needs.
const PROGRAMS: [&str; 2] = ["gnome-shell", "dbus-run-session"];

/// `name` on `PATH`.
pub(super) fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// Whether the programs of the back desk's shell are installed.
pub fn shell_installed() -> bool {
    PROGRAMS.iter().all(|p| on_path(p).is_some())
}

/// Whether a background task can run and browse here.
pub fn installed() -> bool {
    shell_installed() && browser::binary().is_some()
}
