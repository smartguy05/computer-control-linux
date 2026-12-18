//! Where the hidden ("sensitive") apps are right now.
//!
//! Only the shell knows where windows are, so this asks the overlay extension. It
//! fails closed: while any app is marked and the window list cannot be had, there is
//! no screenshot and no input.

use super::overlay::{Overlay, PRIVACY_VERSION};
use cc_core::privacy::{Hidden, Policy, Window, regions};
use cc_core::{CoreError, Result};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;

/// What the user is told when hidden apps cannot be hidden.
pub const NEEDS_OVERLAY: &str = "apps are marked as hidden, and hiding them needs the cclinux overlay \
     extension (version 5 or newer). Install it with scripts/install-extension.sh and log out and \
     in, or clear the hidden apps";

fn refused() -> CoreError {
    CoreError::Desktop(NEEDS_OVERLAY.into())
}

/// The policy plus a connection to the overlay.
pub struct Shield {
    policy: Arc<Policy>,
    overlay: Mutex<Option<Overlay>>,
}

impl Shield {
    pub fn new(policy: Arc<Policy>) -> Self {
        Self {
            policy,
            overlay: Mutex::new(None),
        }
    }

    /// Whether any app is marked. When not, nothing here talks to the shell.
    pub fn is_active(&self) -> bool {
        self.policy.is_active()
    }

    async fn ask(&self) -> Result<String> {
        let mut guard = self.overlay.lock().await;
        if guard.is_none() {
            *guard = Overlay::connect().await;
        }
        let overlay = guard.as_ref().ok_or_else(refused)?;
        if overlay.version < PRIVACY_VERSION {
            return Err(refused());
        }
        overlay.proxy.windows().await.map_err(|e| {
            tracing::warn!("overlay window list failed: {e}");
            refused()
        })
    }

    /// The windows on screen, top-most first. One reconnect, since the extension
    /// may have been reloaded.
    async fn windows(&self) -> Result<Vec<Window>> {
        let json = match self.ask().await {
            Ok(j) => j,
            Err(_) => {
                *self.overlay.lock().await = None;
                self.ask().await?
            }
        };
        regions::parse(&json).ok_or_else(refused)
    }

    /// Ask the shell to redraw, so the screen-cast frame is as new as the window list.
    pub async fn repaint(&self) {
        if let Some(o) = self.overlay.lock().await.as_ref() {
            let _ = o.proxy.repaint().await;
        }
    }

    /// The visible parts of hidden apps, in desktop logical pixels. Empty without
    /// asking when nothing is marked.
    pub async fn hidden(&self) -> Result<Vec<Hidden>> {
        if !self.is_active() {
            return Ok(Vec::new());
        }
        let windows = self.windows().await?;
        Ok(regions::hidden(&windows, &self.policy, Instant::now()))
    }

    /// Refuse a click or scroll at a desktop point that is on a hidden app.
    pub async fn check_point(&self, x: f64, y: f64) -> Result<()> {
        let hidden = self.hidden().await?;
        match regions::blocks(x, y, &hidden) {
            Some(name) => Err(CoreError::Hidden(name.to_string())),
            None => Ok(()),
        }
    }

    /// Refuse typing and keys while a hidden app has the keyboard.
    pub async fn check_keys(&self) -> Result<()> {
        if !self.is_active() {
            return Ok(());
        }
        let windows = self.windows().await?;
        match regions::focused_hidden(&windows, &self.policy, Instant::now()) {
            Some(name) => Err(CoreError::Hidden(name)),
            None => Ok(()),
        }
    }
}
