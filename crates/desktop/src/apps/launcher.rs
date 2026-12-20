//! [`AppLauncher`] for GNOME: `.desktop` entries, `gio launch|open`, and the
//! overlay extension to raise windows (GNOME's focus-stealing prevention).

use super::DesktopEntry;
use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{AppEntry, AppLauncher};
use std::path::Path;

impl From<&DesktopEntry> for AppEntry {
    fn from(entry: &DesktopEntry) -> Self {
        let _ = entry;
        todo!("C3: id, path, name, generic name and keywords of the entry")
    }
}

/// The user's apps on this GNOME desktop. Stateless: apps are listed afresh
/// on every [`AppLauncher::installed`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Launcher;

#[async_trait]
impl AppLauncher for Launcher {
    async fn installed(&self) -> Vec<AppEntry> {
        todo!("C3: super::installed() off the async threads, as AppEntry")
    }
    async fn activate(&self, app: &AppEntry) -> Option<bool> {
        let _ = app;
        todo!("C3: shell::focus::activate_app")
    }
    async fn focus_next(&self) -> bool {
        todo!("C3: shell::focus::focus_next")
    }
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        let _ = app;
        todo!("C3: gio launch")
    }
    async fn open(&self, target: &Path) -> Result<()> {
        let _ = target;
        todo!("C3: gio open")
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
