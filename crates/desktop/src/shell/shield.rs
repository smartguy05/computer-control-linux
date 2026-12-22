//! Where the hidden ("sensitive") apps are right now.
//!
//! Only the shell knows where windows are, so this asks the overlay extension. It
//! fails closed: while any app is marked and the window list cannot be had, there is
//! no screenshot and no input.
//!
//! Input with nothing hidden only tries the list (to keep the model off the
//! assistant's own windows); without the extension that try is not made
//! again for [`Backoff::WAIT`], so each click is not two failed D-Bus
//! connections and two log lines.

use super::overlay::{Overlay, PRIVACY_VERSION};
use cc_core::privacy::{self, Hidden, ListNeed, Policy, Window, regions};
use cc_core::{CoreError, Result};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// What the user is told when hidden apps cannot be hidden.
pub const NEEDS_OVERLAY: &str = "apps are marked as hidden, and hiding them needs the cclinux overlay \
     extension (version 5 or newer). Install it with scripts/install-extension.sh and log out and \
     in, or clear the hidden apps";

/// What the user is told when the settings window is open (and nothing else
/// hidden) and it cannot be kept out of the model's view.
pub const SETTINGS_OPEN: &str = "the settings window is open, and without the cclinux overlay \
     extension the assistant cannot keep it out of view, so it may not see or use the screen \
     while it is open. Close the settings window, then ask again";

/// The refusal for no window list under `policy`: the settings window's own
/// when that window is all that is hidden.
pub fn refusal(policy: &Policy) -> CoreError {
    if policy.only_private_open() {
        CoreError::Desktop(SETTINGS_OPEN.into())
    } else {
        CoreError::Desktop(NEEDS_OVERLAY.into())
    }
}

/// When to try the window list again for input that may go on without it.
#[derive(Debug, Default)]
pub struct Backoff {
    until: Option<Instant>,
}

impl Backoff {
    /// How long a missing extension is not asked for again.
    pub const WAIT: Duration = Duration::from_secs(30);

    /// Whether to try at `now`.
    pub fn should_try(&self, now: Instant) -> bool {
        self.until.is_none_or(|t| now >= t)
    }

    /// A try failed at `now`.
    pub fn failed(&mut self, now: Instant) {
        self.until = Some(now + Self::WAIT);
    }

    /// A try worked.
    pub fn worked(&mut self) {
        self.until = None;
    }
}

/// The policy plus a connection to the overlay.
pub struct Shield {
    policy: Arc<Policy>,
    overlay: Mutex<Option<Overlay>>,
    tries: std::sync::Mutex<Backoff>,
}

impl Shield {
    pub fn new(policy: Arc<Policy>) -> Self {
        Self {
            policy,
            overlay: Mutex::new(None),
            tries: std::sync::Mutex::new(Backoff::default()),
        }
    }

    fn refused(&self) -> CoreError {
        refusal(&self.policy)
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
        let overlay = guard.as_ref().ok_or_else(|| self.refused())?;
        if overlay.version < PRIVACY_VERSION {
            return Err(self.refused());
        }
        overlay.proxy.windows().await.map_err(|e| {
            tracing::warn!("overlay window list failed: {e}");
            self.refused()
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
        regions::parse(&json).ok_or_else(|| self.refused())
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
        match need {
            ListNeed::None => return Ok(None),
            ListNeed::Try if !self.tries.lock().unwrap().should_try(Instant::now()) => {
                return Ok(None);
            }
            _ => {}
        }
        let list = self.windows().await;
        {
            let mut tries = self.tries.lock().unwrap();
            match &list {
                Ok(_) => tries.worked(),
                Err(_) if need == ListNeed::Try => tries.failed(Instant::now()),
                Err(_) => {}
            }
        }
        with_list(need, list)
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

    fn refused() -> CoreError {
        CoreError::Desktop(NEEDS_OVERLAY.into())
    }

    fn message(e: CoreError) -> String {
        match e {
            CoreError::Desktop(m) => m,
            other => panic!("a desktop refusal, not {other:?}"),
        }
    }

    #[test]
    fn the_settings_window_alone_is_named_as_the_reason() {
        let policy = Arc::new(Policy::new(&[], None).with_own_app("dev.cclinux.Assistant"));
        let open = policy.private_window();
        let why = message(refusal(&policy));
        assert!(why.contains("settings window"), "{why}");
        assert!(!why.contains("clear the hidden apps"), "{why}");
        drop(open);
        let marked =
            Arc::new(Policy::new(&["signal".into()], None).with_own_app("dev.cclinux.Assistant"));
        let _open = marked.private_window();
        assert_eq!(
            message(refusal(&marked)),
            NEEDS_OVERLAY,
            "apps are hidden too"
        );
    }

    #[test]
    fn a_missing_extension_is_not_asked_for_on_every_action() {
        let mut b = Backoff::default();
        let now = Instant::now();
        assert!(b.should_try(now));
        b.failed(now);
        assert!(!b.should_try(now + Duration::from_secs(1)));
        assert!(b.should_try(now + Backoff::WAIT));
        b.worked();
        assert!(b.should_try(now));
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
