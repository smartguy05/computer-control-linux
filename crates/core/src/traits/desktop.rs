//! Seeing and driving the desktop. Implemented by `cc-desktop` (Wayland portals)
//! and by [`crate::testing::MockDesktop`].

use crate::action::keys::Chord;
use crate::action::{Button, Point};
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

/// Screen capture plus input injection. Points are fractions of the captured screen.
#[async_trait]
pub trait Desktop: Send + Sync {
    /// Capture the screen the user works on.
    async fn screenshot(&self) -> Result<Screenshot>;
    /// Get ready ahead of the first request (e.g. start the screen stream), so the
    /// first screenshot is fast. Optional.
    async fn warm_up(&self) -> Result<()> {
        Ok(())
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
