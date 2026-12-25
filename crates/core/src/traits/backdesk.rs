//! The back desk: a hidden desktop where background tasks run, out of the
//! user's way. Implemented by `cc-desktop` (a headless gnome-shell driven
//! through Mutter) and by [`crate::testing::MockBackDesk`].
//!
//! It is a [`Desktop`] (the background agent looks at it and clicks on it)
//! plus what the tools and the background hub need: opening things there, the
//! page its browser shows, and the task's lifecycle.

use crate::error::{CoreError, Result};
use crate::traits::{AppEntry, Desktop};
use async_trait::async_trait;

/// Whether the file at `path` is a web page by its name: on the back desk it
/// opens in the task's browser, never in the user's own.
pub fn is_page_file(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| {
        let e = e.to_string_lossy().to_lowercase();
        matches!(
            e.as_str(),
            "html" | "htm" | "xhtml" | "shtml" | "mhtml" | "mht"
        )
    })
}

#[async_trait]
pub trait BackDesk: Desktop {
    /// Open `url`, or an empty window with `None`, in the task's own browser
    /// (a fresh, logged-out profile per task).
    async fn open_browser(&self, url: Option<&str>) -> Result<()>;

    /// Open a local file or folder there with its default app. `target` is as
    /// the model wrote it (`~/Documents/`, an absolute path): the desk expands
    /// `~` itself, and its errors name `target` unchanged. Web pages go through
    /// [`BackDesk::open_browser`] instead.
    async fn open(&self, target: &str) -> Result<()> {
        Err(CoreError::Desktop(format!(
            "{target} cannot be opened in the background"
        )))
    }

    /// Launch an installed app there. Any web browser opens as the task's own,
    /// and an app that is signed in to the user's accounts (mail, chat) is an
    /// error: a background task never works inside them.
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        Err(CoreError::Desktop(format!(
            "{} cannot be opened in the background",
            app.name
        )))
    }

    /// Whether launching `app` now (`None`: the task's browser) is sure to open
    /// a new window: it has none here yet, from this task or an earlier one.
    /// An app that may be running can bring its old window forward instead,
    /// with whatever was left in it. False when that cannot be told.
    async fn opens_new(&self, _app: Option<&AppEntry>) -> bool {
        false
    }

    /// The page the task's browser is showing, if any.
    async fn current_url(&self) -> Option<String>;

    /// A background task started: what the previous one left open is closed.
    async fn begin_task(&self);

    /// The task finished. Its windows stay open (to peek at the result) until
    /// [`BackDesk::release_task`] or the next task.
    fn finish_task(&self);

    /// Close what the last task opened and forget its browser profile.
    async fn release_task(&self);
}
