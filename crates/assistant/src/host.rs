//! What the platform binary hands the assistant: its desktop, its back desk, the
//! tools' view of the platform, the key store and the hidden-apps policy. The
//! binary detects and builds these (Wayland and the headless gnome-shell for
//! `cclinux`); the assistant only uses them through `cc-core` traits and the
//! small traits here.

use crate::peek::PeekSource;
use crate::secrets::Secrets;
use async_trait::async_trait;
use cc_core::privacy::Policy;
use cc_core::traits::{BackDesk, Desktop};
use std::sync::Arc;

/// The platform pieces [`crate::Parts::new`] is built from.
#[derive(Clone)]
pub struct Host {
    /// The user's desktop, when there is one the assistant can see and drive
    /// (`None` outside a Wayland session for `cclinux`).
    pub desktop: Option<Arc<dyn Desktop>>,
    /// The back desk for background tasks, if the binary can offer one. Parts
    /// keeps it only when [`crate::back_desk_wanted`] says so, so a binary may
    /// build it whenever the session allows and leave the rest of the rule here.
    pub back: Option<BackHost>,
    /// App launching and the file index, for the tools.
    pub platform: cc_tools::Platform,
    /// Where API keys come from.
    pub secrets: Arc<dyn Secrets>,
    /// The apps hidden from the model, shared with the desktop and the pill's menu.
    pub privacy: Arc<Policy>,
}

/// The back desk, as the assistant uses it: the background agent's desktop and
/// tools ([`BackDesk`]), its lifecycle ([`BackDeskLife`], driven by the daemon)
/// and the live view ([`PeekSource`]). On `cclinux` all three are one
/// `cc_desktop::backdesk::BackDesktop` behind adapters in `crates/app`.
#[derive(Clone)]
pub struct BackHost {
    pub desk: Arc<dyn BackDesk>,
    pub life: Arc<dyn BackDeskLife>,
    pub peek: Arc<dyn PeekSource>,
}

/// Starting and stopping the back desk itself, outside any task.
#[async_trait]
pub trait BackDeskLife: Send + Sync {
    /// Clean up a back desk a crashed run left behind.
    async fn reap_leftovers(&self);
    /// Stop the back desk after it has been idle for a while (runs in the
    /// background until the process ends).
    fn watch_idle(&self);
    /// Stop it now.
    async fn stop(&self);
    /// Whether all it needs is installed. Without that the assistant never
    /// chooses the background by itself: the request would end in an error.
    fn ready(&self) -> bool {
        true
    }
    /// Whether it failed to start the last time it was needed.
    fn could_not_start(&self) -> bool {
        false
    }
}

/// Desktop notifications with buttons: how a finished background task reaches
/// the user when the overlay cannot show cards.
#[async_trait]
pub trait Notifier: Send + Sync {
    /// Whether to use it now: not while the overlay shows the cards.
    fn wanted(&self) -> bool {
        true
    }
    /// Show `title` and `summary` with `buttons` (`key=Label`) and wait. The
    /// chosen button's key, or `None` when it was dismissed or cannot be shown.
    async fn notify(&self, title: &str, summary: &str, buttons: &[String]) -> Option<String>;
}
