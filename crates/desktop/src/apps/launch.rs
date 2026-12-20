//! Launch apps and open files with the user's defaults.

use super::DesktopEntry;
use cc_core::{CoreError, Result};
use std::path::Path;

/// Launch an app through `gio launch`, which honours the entry's Exec and DBusActivatable.
pub async fn launch(entry: &DesktopEntry) -> Result<()> {
    launch_file(&entry.path, &entry.name).await
}

/// [`launch`] for the `.desktop` file at `path`; `name` is for the error.
pub async fn launch_file(path: &Path, name: &str) -> Result<()> {
    let status = tokio::process::Command::new("gio")
        .arg("launch")
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .map_err(|e| CoreError::Desktop(format!("could not run gio: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(CoreError::Desktop(format!("could not launch {name}")))
    }
}

/// Open a file or folder with its default app (`gio open`).
pub async fn open_path(path: &Path) -> Result<()> {
    tokio::process::Command::new("gio")
        .arg("open")
        .arg(path)
        .stdin(std::process::Stdio::null())
        .spawn()
        .map_err(|e| CoreError::Desktop(format!("could not open {}: {e}", path.display())))?;
    Ok(())
}
