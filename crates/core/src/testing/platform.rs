//! Test doubles for what tools need from a platform: launching apps, the back
//! desk and the file index. They record every call.

use super::MockDesktop;
use crate::action::keys::Chord;
use crate::action::{Button, Point, Rect};
use crate::error::{CoreError, Result};
use crate::traits::{AppEntry, AppLauncher, BackDesk, Desktop, FileIndex, MonitorInfo, Screenshot};
use async_trait::async_trait;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// An [`AppEntry`] for tests: `id` is e.g. `org.gnome.Calculator.desktop`.
pub fn app_entry(id: &str, name: &str) -> AppEntry {
    AppEntry {
        id: id.into(),
        path: PathBuf::from("/usr/share/applications").join(id),
        name: name.into(),
        generic_name: None,
        keywords: Vec::new(),
    }
}

/// A call to [`MockLauncher`]. Apps are recorded by id.
#[derive(Debug, Clone, PartialEq)]
pub enum LaunchCall {
    Activate(String),
    FocusNext,
    Launch(String),
    Open(PathBuf),
    /// [`AppLauncher::show_in_folder`]: the file shown in its folder.
    ShowInFolder(PathBuf),
}

/// Installed apps from a list; running apps, focus support and failures as set.
#[derive(Default)]
pub struct MockLauncher {
    pub apps: Vec<AppEntry>,
    /// Ids of the apps with a window open. `None`: the desktop cannot raise
    /// windows (as without the overlay), so `activate` answers `None`.
    pub running: Option<Vec<String>>,
    /// What `focus_next` answers.
    pub raises: bool,
    /// `launch` and `open` fail.
    pub fail: bool,
    pub calls: Mutex<Vec<LaunchCall>>,
}

impl MockLauncher {
    pub fn with_apps(apps: impl IntoIterator<Item = AppEntry>) -> Self {
        Self {
            apps: apps.into_iter().collect(),
            ..Self::default()
        }
    }
    pub fn calls(&self) -> Vec<LaunchCall> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: LaunchCall) {
        self.calls.lock().unwrap().push(call);
    }
    fn result(&self, what: &str) -> Result<()> {
        if self.fail {
            Err(CoreError::Desktop(format!("could not open {what}")))
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl AppLauncher for MockLauncher {
    async fn installed(&self) -> Vec<AppEntry> {
        self.apps.clone()
    }
    async fn activate(&self, app: &AppEntry) -> Option<bool> {
        self.log(LaunchCall::Activate(app.id.clone()));
        self.running.as_ref().map(|r| r.contains(&app.id))
    }
    async fn focus_next(&self) -> bool {
        self.log(LaunchCall::FocusNext);
        self.raises
    }
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        self.log(LaunchCall::Launch(app.id.clone()));
        self.result(&app.name)
    }
    async fn open(&self, target: &Path) -> Result<()> {
        self.log(LaunchCall::Open(target.to_path_buf()));
        self.result(&target.display().to_string())
    }

    async fn show_in_folder(&self, file: &Path) -> Result<()> {
        self.log(LaunchCall::ShowInFolder(file.to_path_buf()));
        self.result(&file.display().to_string())
    }
}

/// A call to [`MockBackDesk`] (its [`Desktop`] calls go to [`MockBackDesk::screen`]).
#[derive(Debug, Clone, PartialEq)]
pub enum BackCall {
    OpenBrowser(Option<String>),
    /// The target as the tool was given it (`~` not expanded).
    Open(String),
    Launch(String),
    CurrentUrl,
    BeginTask,
    FinishTask,
    ReleaseTask,
}

/// A back desk whose browser shows `url`; its screen is a [`MockDesktop`].
#[derive(Default)]
pub struct MockBackDesk {
    pub screen: MockDesktop,
    pub url: Mutex<Option<String>>,
    pub calls: Mutex<Vec<BackCall>>,
}

impl MockBackDesk {
    /// A back desk whose browser shows `url`.
    pub fn showing(url: &str) -> Self {
        Self {
            url: Mutex::new(Some(url.into())),
            ..Self::default()
        }
    }
    pub fn calls(&self) -> Vec<BackCall> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: BackCall) {
        self.calls.lock().unwrap().push(call);
    }
}

#[async_trait]
impl Desktop for MockBackDesk {
    async fn screenshot(&self) -> Result<Screenshot> {
        self.screen.screenshot().await
    }
    async fn monitors(&self) -> Vec<MonitorInfo> {
        self.screen.monitors().await
    }
    async fn shown(&self) -> Rect {
        self.screen.shown().await
    }
    async fn move_pointer(&self, to: Point) -> Result<()> {
        self.screen.move_pointer(to).await
    }
    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()> {
        self.screen.click(at, button, double).await
    }
    async fn scroll(&self, at: Point, pixels: i32) -> Result<()> {
        self.screen.scroll(at, pixels).await
    }
    async fn type_text(&self, text: &str) -> Result<()> {
        self.screen.type_text(text).await
    }
    async fn key(&self, chord: &Chord) -> Result<()> {
        self.screen.key(chord).await
    }
}

#[async_trait]
impl BackDesk for MockBackDesk {
    async fn open_browser(&self, url: Option<&str>) -> Result<()> {
        self.log(BackCall::OpenBrowser(url.map(Into::into)));
        if let Some(u) = url {
            *self.url.lock().unwrap() = Some(u.into());
        }
        Ok(())
    }
    async fn open(&self, target: &str) -> Result<()> {
        self.log(BackCall::Open(target.into()));
        Ok(())
    }
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        self.log(BackCall::Launch(app.id.clone()));
        Ok(())
    }
    async fn opens_new(&self, app: Option<&AppEntry>) -> bool {
        !self.calls().iter().any(|c| match (c, app) {
            (BackCall::Launch(id), Some(app)) => *id == app.id,
            (BackCall::OpenBrowser(_), None) => true,
            _ => false,
        })
    }
    async fn current_url(&self) -> Option<String> {
        self.log(BackCall::CurrentUrl);
        self.url.lock().unwrap().clone()
    }
    async fn begin_task(&self) {
        self.log(BackCall::BeginTask);
    }
    fn finish_task(&self) {
        self.log(BackCall::FinishTask);
    }
    async fn release_task(&self) {
        self.log(BackCall::ReleaseTask);
    }
}

/// A file index that returns `hits` for any words and records the queries.
#[derive(Default)]
pub struct MockFileIndex {
    pub hits: Vec<PathBuf>,
    pub queries: Mutex<Vec<Vec<String>>>,
}

impl MockFileIndex {
    pub fn with_hits(hits: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            hits: hits.into_iter().collect(),
            ..Self::default()
        }
    }
    pub fn queries(&self) -> Vec<Vec<String>> {
        self.queries.lock().unwrap().clone()
    }
}

#[async_trait]
impl FileIndex for MockFileIndex {
    async fn search(&self, words: &[String], limit: usize) -> Vec<PathBuf> {
        self.queries.lock().unwrap().push(words.to_vec());
        self.hits.iter().take(limit).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_launcher_finds_with_the_shared_matcher() {
        let l = MockLauncher::with_apps([
            app_entry("org.gnome.Calculator.desktop", "Calculator"),
            app_entry("firefox.desktop", "Firefox Web Browser"),
        ]);
        assert_eq!(l.find("firefox").await.unwrap().id, "firefox.desktop");
        assert!(l.find("gimp").await.is_none());
    }

    #[tokio::test]
    async fn the_back_desk_is_a_desktop_too() {
        let desk: std::sync::Arc<dyn BackDesk> =
            std::sync::Arc::new(MockBackDesk::showing("https://a"));
        assert_eq!(desk.current_url().await.as_deref(), Some("https://a"));
        let screen: std::sync::Arc<dyn Desktop> = desk;
        assert!(screen.screenshot().await.is_ok());
    }
}
