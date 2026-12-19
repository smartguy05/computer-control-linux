//! The clipboard, for pasting long text. Only the shell can set the clipboard
//! reliably on GNOME Wayland, so this asks the overlay extension (v6).
//!
//! The model never reads the clipboard: the extension saves what was there and
//! puts it back after the paste, and nothing of it comes to this process.

use super::overlay::{CLIPBOARD_VERSION, Overlay};
use crate::input::{self, Keys};
use cc_core::privacy::regions;
use cc_core::{CoreError, Result};
use std::time::Duration;
use tokio::sync::Mutex;

/// How long the pasted text stays on the clipboard before the old content comes
/// back. Apps read the clipboard after the paste key, sometimes a little later.
const SETTLE: Duration = Duration::from_millis(400);

/// A lazily connected clipboard.
#[derive(Default)]
pub struct Clipboard {
    overlay: Mutex<Option<Overlay>>,
}

fn err(e: zbus::Error) -> CoreError {
    CoreError::Desktop(format!("clipboard: {e}"))
}

impl Clipboard {
    pub fn new() -> Self {
        Self::default()
    }

    /// The overlay, when it is running and new enough. Connects on first use and
    /// after a failed call (the extension may have been reloaded or updated).
    async fn overlay(&self) -> Option<Overlay> {
        let mut guard = self.overlay.lock().await;
        if guard.as_ref().is_none_or(|o| o.version < CLIPBOARD_VERSION) {
            *guard = Overlay::connect().await;
        }
        guard
            .as_ref()
            .filter(|o| o.version >= CLIPBOARD_VERSION)
            .cloned()
    }

    /// Whether a paste can be done now.
    pub async fn available(&self) -> bool {
        self.overlay().await.is_some()
    }

    /// Save the clipboard and put `text` on it. Returns whether the focused window
    /// is a terminal (which pastes with Ctrl+Shift+V).
    pub async fn begin(&self, text: &str) -> Result<bool> {
        let o = self
            .overlay()
            .await
            .ok_or_else(|| CoreError::Desktop("clipboard: overlay v6 not running".into()))?;
        let terminal = match o
            .proxy
            .windows()
            .await
            .ok()
            .and_then(|j| regions::parse(&j))
        {
            Some(windows) => windows
                .iter()
                .find(|w| w.focused)
                .is_some_and(|w| crate::input::entry::is_terminal(&w.app)),
            None => false,
        };
        if let Err(e) = o.proxy.paste_begin(text).await {
            *self.overlay.lock().await = None;
            return Err(err(e));
        }
        Ok(terminal)
    }

    /// Put back what [`Clipboard::begin`] saved.
    pub async fn end(&self) {
        if let Some(o) = self.overlay.lock().await.as_ref()
            && let Err(e) = o.proxy.paste_end().await
        {
            tracing::warn!("clipboard: could not restore ({e}); the extension restores it itself");
        }
    }

    /// Paste `text` into the focused app with `keys`, then put the old clipboard
    /// back. The caller has checked that no hidden app has the keyboard. Without
    /// the overlay the text is typed instead.
    pub async fn paste(&self, keys: &(impl Keys + Sync), text: &str) -> Result<()> {
        let terminal = match self.begin(text).await {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("{e}; typing the text instead");
                return input::enter_without_clipboard(keys, text).await;
            }
        };
        let r = input::chord(keys, &input::entry::paste_chord(terminal)).await;
        tokio::time::sleep(SETTLE).await;
        self.end().await;
        r
    }
}
