//! [`AppLauncher`] for GNOME: `.desktop` entries, `gio launch|open`, and the
//! overlay extension to raise windows (GNOME's focus-stealing prevention).

use super::DesktopEntry;
use crate::shell::focus;
use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{AppEntry, AppLauncher};
use std::path::Path;

impl From<&DesktopEntry> for AppEntry {
    fn from(entry: &DesktopEntry) -> Self {
        AppEntry {
            id: entry.id.clone(),
            path: entry.path.clone(),
            name: entry.name.clone(),
            generic_name: entry.generic_name.clone(),
            keywords: entry.keywords.clone(),
        }
    }
}

/// The user's apps on this GNOME desktop. Stateless: apps are listed afresh
/// on every [`AppLauncher::installed`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Launcher;

#[async_trait]
impl AppLauncher for Launcher {
    async fn installed(&self) -> Vec<AppEntry> {
        tokio::task::spawn_blocking(|| super::installed().iter().map(AppEntry::from).collect())
            .await
            .unwrap_or_default()
    }
    async fn activate(&self, app: &AppEntry) -> Option<bool> {
        focus::activate_app(&app.id).await
    }
    async fn focus_next(&self) -> bool {
        focus::focus_next().await
    }
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        super::launch_file(&app.path, &app.name).await
    }
    async fn open(&self, target: &Path) -> Result<()> {
        super::open_path(target).await
    }
    /// The file selected in Files; its folder when no file manager answers.
    async fn show_in_folder(&self, file: &Path) -> Result<()> {
        match super::reveal::show_items(file).await {
            Ok(()) => Ok(()),
            Err(e) => {
                tracing::debug!("{e}; opening the folder");
                match file.parent() {
                    Some(dir) => super::open_path(dir).await,
                    None => Err(e),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_keeps_what_matching_and_launching_need() {
        let path = Path::new("/a/org.gnome.Calculator.desktop");
        let text = "[Desktop Entry]\nType=Application\nName=Calculator\nGenericName=Calculator\nKeywords=math;arithmetic;\nExec=gnome-calculator\n";
        let entry = super::super::parse(path, text).unwrap();
        let app = AppEntry::from(&entry);
        assert_eq!(app.id, "org.gnome.Calculator.desktop");
        assert_eq!(app.path, path);
        assert_eq!(app.name, "Calculator");
        assert_eq!(app.generic_name.as_deref(), Some("Calculator"));
        assert_eq!(app.keywords, ["math", "arithmetic"]);
    }

    /// The old `cc_desktop::apps::find_best` and the shared matcher agree.
    #[test]
    fn matches_like_desktop_entries_do() {
        let path = Path::new("/a/firefox.desktop");
        let text = "[Desktop Entry]\nType=Application\nName=Firefox Web Browser\nGenericName=Web Browser\nExec=firefox %u\n";
        let entries = vec![super::super::parse(path, text).unwrap()];
        let apps: Vec<AppEntry> = entries.iter().map(AppEntry::from).collect();
        for q in ["firefox", "web browser", "Firefox Web Browser", "gimp"] {
            assert_eq!(
                cc_core::app_match::find_best(&apps, q).map(|a| a.id.clone()),
                super::super::find_best(&entries, q).map(|e| e.id.clone()),
                "{q}"
            );
        }
    }
}
