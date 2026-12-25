//! Finding, launching and opening things on the user's desktop. Implemented by
//! `cc-desktop` (`.desktop` entries, `gio`, the overlay's focus calls) and by
//! [`crate::testing::MockLauncher`]. The `open_app`, `open` and `draft_email`
//! tools in `cc-tools` use it, so they need no platform crate.

use crate::error::Result;
use async_trait::async_trait;
use std::path::{Path, PathBuf};

/// An installed app as the launcher knows it. The fields are what
/// [`crate::app_match::find_best`] matches a user's words against.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AppEntry {
    /// The id the platform knows the app by, e.g. `org.gnome.Calculator.desktop`
    /// (or a shortcut's file name, `Calculator.lnk`). Privacy rules
    /// ([`crate::privacy::Policy::is_sensitive`]) are checked against it.
    pub id: String,
    /// Where the app is launched from: the `.desktop` file, a shortcut, …
    pub path: PathBuf,
    /// The name shown to the user (and said back by the tool).
    pub name: String,
    pub generic_name: Option<String>,
    /// Lower-case search words.
    pub keywords: Vec<String>,
}

/// Apps and default handlers on the user's own desktop. Object-safe: tools hold
/// an `Arc<dyn AppLauncher>`.
#[async_trait]
pub trait AppLauncher: Send + Sync {
    /// Every visible installed app. May read the disk.
    async fn installed(&self) -> Vec<AppEntry>;

    /// The installed app that best matches a user's words (`"calculator"`,
    /// `"web browser"`), with [`crate::app_match::find_best`]. Platforms with a
    /// better search may override it.
    async fn find(&self, words: &str) -> Option<AppEntry> {
        crate::app_match::find_best(&self.installed().await, words).cloned()
    }

    /// Bring `app`'s window to the front if it is running. `None` when the
    /// desktop cannot do that, `Some(false)` when the app has no window.
    async fn activate(&self, app: &AppEntry) -> Option<bool>;

    /// Ask the desktop to raise whatever window appears next (after a launch or
    /// open). False when it cannot.
    async fn focus_next(&self) -> bool;

    /// Start `app`. Returns once it has been started (not once its window shows).
    async fn launch(&self, app: &AppEntry) -> Result<()>;

    /// Open a file, folder or `http(s)` URL (carried as a path) with its default app.
    async fn open(&self, target: &Path) -> Result<()>;

    /// Show `file` in its folder (the file manager, the file selected where
    /// the desktop can), never opening or running the file itself. By
    /// default its folder is opened.
    async fn show_in_folder(&self, file: &Path) -> Result<()> {
        match file.parent() {
            Some(dir) => self.open(dir).await,
            None => Err(crate::CoreError::Desktop(format!(
                "{} has no folder",
                file.display()
            ))),
        }
    }
}
