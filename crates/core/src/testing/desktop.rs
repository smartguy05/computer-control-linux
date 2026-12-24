//! [`MockDesktop`]: records calls and returns a tiny fake screenshot; can hide
//! an app, and can be blocked (the screen cannot be seen, as while the computer
//! is locked) or fail its captures.

use crate::action::keys::Chord;
use crate::action::{Button, Point, Rect};
use crate::error::{CoreError, Result};
use crate::privacy::{HiddenApp, Policy};
use crate::screen_block::ScreenBlock;
use crate::traits::{AppInfo, Desktop, MonitorInfo, Screenshot};
use async_trait::async_trait;
use std::sync::{Arc, Mutex};

/// One call made on [`MockDesktop`].
#[derive(Debug, Clone, PartialEq)]
pub enum DesktopCall {
    Screenshot,
    /// A capture of one monitor.
    ScreenshotOf(usize),
    Move(Point),
    Click(Point, Button, bool),
    Scroll(Point, i32),
    Type(String),
    Key(Chord),
}

/// A desktop that records calls and returns a tiny fake screenshot.
#[derive(Default)]
pub struct MockDesktop {
    pub calls: Mutex<Vec<DesktopCall>>,
    /// Monitors side by side, each an equal slice of the desktop's width.
    pub monitors: usize,
    last: Mutex<Option<usize>>,
    /// Apps the user has hidden: see [`MockDesktop::with_hidden`].
    hidden: Option<(Arc<Policy>, Vec<HiddenApp>)>,
    /// For each screenshot, the apps blurred in it.
    shots: Mutex<Vec<Vec<String>>>,
    /// The screen cannot be seen: see [`MockDesktop::with_blocked`].
    blocked: Mutex<Option<ScreenBlock>>,
    /// The block is not told by [`Desktop::screen_block`]: see
    /// [`MockDesktop::with_unreported_block`].
    unreported: bool,
    /// Captures fail with `CoreError::Desktop(this)`: see
    /// [`MockDesktop::with_capture_error`].
    capture_error: Option<String>,
    /// The window in front: see [`MockDesktop::with_focused`].
    focused: Option<AppInfo>,
}

impl MockDesktop {
    /// A desktop with `n` monitors side by side.
    pub fn with_monitors(n: usize) -> Self {
        Self {
            monitors: n,
            ..Self::default()
        }
    }
    /// A desktop with `app`'s window `title` in front.
    pub fn with_focused(app: &str, title: &str) -> Self {
        Self {
            focused: Some(AppInfo {
                name: app.into(),
                window_title: Some(title.into()),
            }),
            ..Self::default()
        }
    }
    /// A desktop where the app `id` (called `name`) covers the left half of the
    /// screen and has the keyboard. While `policy` hides it, clicks and scrolls
    /// there, and all typing and keys, fail with [`CoreError::Hidden`].
    pub fn with_hidden(policy: Arc<Policy>, id: &str, name: &str) -> Self {
        Self {
            hidden: Some((
                policy,
                vec![HiddenApp {
                    app: id.into(),
                    name: name.into(),
                }],
            )),
            ..Self::default()
        }
    }
    /// With one more app on screen that the same policy may hide.
    pub fn and_hidden(mut self, id: &str, name: &str) -> Self {
        if let Some((_, apps)) = &mut self.hidden {
            apps.push(HiddenApp {
                app: id.into(),
                name: name.into(),
            });
        }
        self
    }
    /// A desktop whose screen cannot be seen for `reason` (the computer is
    /// locked, a permission prompt is up): screenshots and all input fail with
    /// [`CoreError::ScreenUnavailable`] and are not logged, as a real desktop
    /// refuses them, until [`set_blocked`](Self::set_blocked)`(None)`.
    pub fn with_blocked(reason: ScreenBlock) -> Self {
        Self {
            blocked: Mutex::new(Some(reason)),
            ..Self::default()
        }
    }
    /// As [`with_blocked`](Self::with_blocked), but [`Desktop::screen_block`]
    /// does not tell it (a desktop that only refuses, as ccwin before it
    /// re-pins).
    pub fn with_unreported_block(reason: ScreenBlock) -> Self {
        Self {
            unreported: true,
            ..Self::with_blocked(reason)
        }
    }
    /// Block the screen for `reason`, or unblock it with `None`.
    pub fn set_blocked(&self, reason: Option<ScreenBlock>) {
        *self.blocked.lock().unwrap() = reason;
    }
    /// A desktop whose screenshots fail with `CoreError::Desktop(message)` (an
    /// ordinary capture failure, or a legacy Windows text such as
    /// `"locked: ..."`). Input works.
    pub fn with_capture_error(message: &str) -> Self {
        Self {
            capture_error: Some(message.into()),
            ..Self::default()
        }
    }
    /// The block's error, while the screen is blocked.
    fn unseen(&self) -> Result<()> {
        match *self.blocked.lock().unwrap() {
            Some(reason) => Err(CoreError::screen_unavailable(
                reason,
                "mock desktop: the screen is blocked",
            )),
            None => Ok(()),
        }
    }
    /// What a capture does before it is taken: blocked, or failing.
    fn before_capture(&self) -> Result<()> {
        self.unseen()?;
        match &self.capture_error {
            Some(message) => Err(CoreError::Desktop(message.clone())),
            None => Ok(()),
        }
    }
    fn hidden_now(&self) -> Vec<&HiddenApp> {
        let Some((policy, apps)) = &self.hidden else {
            return Vec::new();
        };
        let now = std::time::Instant::now();
        apps.iter()
            .filter(|a| policy.is_hidden(&a.app, now))
            .collect()
    }
    fn guard(&self, at: Option<Point>) -> Result<()> {
        self.unseen()?;
        match self.hidden_now().first() {
            Some(app) if at.is_none_or(|p| p.x < 0.5) => Err(CoreError::Hidden(app.name.clone())),
            _ => Ok(()),
        }
    }
    /// For each screenshot taken, the IDs of the apps blurred in it (the
    /// hidden app while its policy hides it, as a real desktop decides).
    pub fn shots(&self) -> Vec<Vec<String>> {
        self.shots.lock().unwrap().clone()
    }
    pub fn calls(&self) -> Vec<DesktopCall> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: DesktopCall) {
        self.calls.lock().unwrap().push(call);
    }
}

#[async_trait]
impl Desktop for MockDesktop {
    async fn screenshot(&self) -> Result<Screenshot> {
        self.before_capture()?;
        self.log(DesktopCall::Screenshot);
        let blurred = self
            .hidden_now()
            .iter()
            .map(|a| a.app.clone())
            .collect();
        self.shots.lock().unwrap().push(blurred);
        Ok(Screenshot {
            jpeg: vec![0xFF, 0xD8, 0xFF, 0xD9],
            width: 1920,
            height: 1080,
        })
    }
    async fn screenshot_of(&self, monitor: Option<usize>) -> Result<Screenshot> {
        self.before_capture()?;
        *self.last.lock().unwrap() = monitor;
        match monitor {
            Some(n) => self.log(DesktopCall::ScreenshotOf(n)),
            None => return self.screenshot().await,
        }
        Ok(Screenshot {
            jpeg: vec![0xFF, 0xD8, 0xFF, 0xD9],
            width: 1920,
            height: 1080,
        })
    }
    async fn monitors(&self) -> Vec<MonitorInfo> {
        (1..=self.monitors)
            .map(|index| MonitorInfo {
                index,
                width: 1920,
                height: 1080,
                position: String::new(),
                primary: index == 1,
            })
            .collect()
    }
    async fn shown(&self) -> Rect {
        match *self.last.lock().unwrap() {
            Some(n) if self.monitors > 0 => {
                let w = 1.0 / self.monitors as f64;
                Rect {
                    x: (n - 1) as f64 * w,
                    y: 0.0,
                    width: w,
                    height: 1.0,
                }
            }
            _ => Rect::FULL,
        }
    }
    async fn hidden(&self) -> Vec<HiddenApp> {
        self.hidden_now().into_iter().cloned().collect()
    }
    async fn focused_app(&self) -> Option<AppInfo> {
        self.focused.clone()
    }
    async fn screen_block(&self) -> Option<ScreenBlock> {
        if self.unreported {
            return None;
        }
        *self.blocked.lock().unwrap()
    }
    async fn move_pointer(&self, to: Point) -> Result<()> {
        self.guard(Some(to))?;
        self.log(DesktopCall::Move(to));
        Ok(())
    }
    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()> {
        self.guard(Some(at))?;
        self.log(DesktopCall::Click(at, button, double));
        Ok(())
    }
    async fn scroll(&self, at: Point, pixels: i32) -> Result<()> {
        self.guard(Some(at))?;
        self.log(DesktopCall::Scroll(at, pixels));
        Ok(())
    }
    async fn type_text(&self, text: &str) -> Result<()> {
        self.guard(None)?;
        self.log(DesktopCall::Type(text.into()));
        Ok(())
    }
    async fn key(&self, chord: &Chord) -> Result<()> {
        self.guard(None)?;
        self.log(DesktopCall::Key(chord.clone()));
        Ok(())
    }
}
