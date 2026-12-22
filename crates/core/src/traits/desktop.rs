//! Seeing and driving the desktop. Implemented by `cc-desktop` (Wayland portals)
//! and by [`crate::testing::MockDesktop`].

use crate::action::keys::Chord;
use crate::action::{Button, Point, Rect};
use crate::error::Result;
use async_trait::async_trait;

/// A captured screen image, already JPEG-encoded and downscaled for the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Screenshot {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// The focused application, when the accessibility layer can tell.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AppInfo {
    pub name: String,
    pub window_title: Option<String>,
}

/// One monitor the model can choose with `look`.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    /// From 1, left to right (then top to bottom).
    pub index: usize,
    /// Size in logical pixels.
    pub width: u32,
    pub height: u32,
    /// Where it sits among the others: "left", "middle", "right", "top", "bottom".
    pub position: String,
    pub primary: bool,
}

impl MonitorInfo {
    /// e.g. `monitor 2 (2560×1440, right)`.
    pub fn describe(&self) -> String {
        let mut s = format!("monitor {} ({}×{}", self.index, self.width, self.height);
        if !self.position.is_empty() {
            s.push_str(", ");
            s.push_str(&self.position);
        }
        if self.primary {
            s.push_str(", primary");
        }
        s.push(')');
        s
    }
}

/// Screen capture plus input injection. Points are fractions of the captured screen.
#[async_trait]
pub trait Desktop: Send + Sync {
    /// Capture the screen the user works on.
    async fn screenshot(&self) -> Result<Screenshot>;
    /// Capture one monitor (its `index` from [`Desktop::monitors`]), or all with `None`.
    /// Later input is relative to this capture. Desktops with one monitor ignore the choice.
    async fn screenshot_of(&self, monitor: Option<usize>) -> Result<Screenshot> {
        let _ = monitor;
        self.screenshot().await
    }
    /// The monitors that can be captured. Empty when there is no choice to make.
    async fn monitors(&self) -> Vec<MonitorInfo> {
        Vec::new()
    }
    /// The part of the whole desktop the last capture showed, as fractions of the
    /// desktop. Marks are drawn over the whole desktop, so they go through this.
    async fn shown(&self) -> Rect {
        Rect::FULL
    }
    /// The apps on screen that the user has hidden from the model (they are blurred
    /// in captures and refuse input with [`crate::CoreError::Hidden`], which carries
    /// the app's name).
    async fn hidden(&self) -> Vec<crate::privacy::HiddenApp> {
        Vec::new()
    }
    /// Get ready ahead of the first request (e.g. start the screen stream), so the
    /// first screenshot is fast. Optional.
    async fn warm_up(&self) -> Result<()> {
        Ok(())
    }
    /// Why the screen cannot be seen or used right now, when the desktop knows
    /// it cheaply and for certain (the computer is locked, a permission prompt
    /// is up); `None` otherwise, and by default. The agent asks before a step
    /// that needs the screen, so no approval is asked for a step that cannot
    /// run. Captures and input still refuse with `CoreError::ScreenUnavailable`.
    async fn screen_block(&self) -> Option<crate::ScreenBlock> {
        None
    }
    /// Move the pointer.
    async fn move_pointer(&self, to: Point) -> Result<()>;
    /// Click (after moving to `at`).
    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()>;
    /// Scroll at `at`; positive `pixels` scrolls up.
    async fn scroll(&self, at: Point, pixels: i32) -> Result<()>;
    /// Type text into the focused control.
    async fn type_text(&self, text: &str) -> Result<()>;
    /// Press a key chord.
    async fn key(&self, chord: &Chord) -> Result<()>;
    /// Describe the focused app, if known. Treated as untrusted data in prompts.
    async fn focused_app(&self) -> Option<AppInfo> {
        None
    }
}
