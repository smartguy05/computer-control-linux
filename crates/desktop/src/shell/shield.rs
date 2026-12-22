//! Where the hidden ("sensitive") apps are right now.
//!
//! Only the shell knows where windows are, so this asks the overlay extension. It
//! fails closed: while any app is marked and the window list cannot be had, there is
//! no screenshot and no input.

use super::overlay::{Overlay, PRIVACY_VERSION};
use cc_core::privacy::{self, Hidden, ListNeed, Policy, Window, regions};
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

    /// The window list as far as an input action needs it ([`with_list`]).
    async fn input_list(&self) -> Result<Option<Vec<Window>>> {
        let need = self.policy.input_needs_list();
        if need == ListNeed::None {
            return Ok(None);
        }
        with_list(need, self.windows().await)
    }

    /// Refuse a click or scroll at a desktop point that is on a hidden app or
    /// on one of the assistant's own windows (the panel, the settings window).
    pub async fn check_point(&self, x: f64, y: f64) -> Result<()> {
        match self.input_list().await? {
            Some(windows) => privacy::check_point(&windows, &self.policy, x, y, Instant::now()),
            None => Ok(()),
        }
    }

    /// Refuse typing and keys while a hidden app or the assistant's own
    /// window has the keyboard.
    pub async fn check_keys(&self) -> Result<()> {
        match self.input_list().await? {
            Some(windows) => privacy::check_keys(&windows, &self.policy, Instant::now()),
            None => Ok(()),
        }
    }
}

/// What an input action goes on with: no list when none is needed, the list
/// when it could be had, and without one only when it may (`Try`: the panel
/// is kept from the model where the overlay extension can tell where it is,
/// and input works without the extension as before; `Must`: hidden apps or
/// the settings window open, so no list is a refusal).
pub fn with_list(need: ListNeed, list: Result<Vec<Window>>) -> Result<Option<Vec<Window>>> {
    match need {
        ListNeed::None => Ok(None),
        ListNeed::Try => Ok(list.ok()),
        ListNeed::Must => list.map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::privacy::Area;

    fn panel() -> Vec<Window> {
        vec![Window {
            app: "dev.cclinux.Assistant".into(),
            name: "Computer Control".into(),
            area: Area::new(0.0, 0.0, 400.0, 400.0),
            focused: true,
        }]
    }

    #[test]
    fn input_goes_on_without_a_list_only_when_it_may() {
        assert_eq!(with_list(ListNeed::None, Err(refused())).unwrap(), None);
        assert_eq!(with_list(ListNeed::Try, Err(refused())).unwrap(), None);
        assert!(with_list(ListNeed::Must, Err(refused())).is_err());
        assert_eq!(
            with_list(ListNeed::Try, Ok(panel())).unwrap(),
            Some(panel())
        );
    }

    #[test]
    fn the_panel_is_refused_once_the_list_is_had() {
        let policy = Arc::new(Policy::new(&[], None).with_own_app("dev.cclinux.Assistant"));
        let windows = with_list(policy.input_needs_list(), Ok(panel()))
            .unwrap()
            .unwrap();
        let now = Instant::now();
        assert!(privacy::check_point(&windows, &policy, 10.0, 10.0, now).is_err());
        assert!(privacy::check_keys(&windows, &policy, now).is_err());
        // While the settings window is open nothing goes on without the list.
        let _open = policy.private_window();
        assert_eq!(policy.input_needs_list(), ListNeed::Must);
        assert!(with_list(policy.input_needs_list(), Err(refused())).is_err());
    }
}
