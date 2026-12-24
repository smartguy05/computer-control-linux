//! The binary's on-screen surfaces beyond the UI event channel, and what the
//! overlay can show at the moment it is asked.

use crate::overlay::Connected;
use crate::{Notifier, OverlayCaps, OverlaySink};
use async_trait::async_trait;
use std::sync::Arc;

/// The binary's on-screen surfaces beyond the UI event channel.
#[derive(Clone, Default)]
pub struct Shell {
    /// The overlay, when one is connected for the whole run. The talk shortcut
    /// opens its text box.
    pub overlay: Option<Arc<dyn OverlaySink>>,
    /// What that overlay can show. Without cards, hand-offs and reminders go
    /// to `notifier`.
    pub caps: OverlayCaps,
    /// An overlay that may come and go while the session runs (`cclinux`: the
    /// GNOME Shell extension over D-Bus). When set, it decides instead of
    /// `overlay` and `caps`, each time they are needed.
    pub link: Option<crate::OverlayLink>,
    /// Desktop notifications with buttons, used only when the overlay cannot
    /// show cards.
    pub notifier: Option<Arc<dyn Notifier>>,
}

impl Shell {
    /// The overlay there is now.
    pub(super) fn connected(&self) -> Option<Connected> {
        match &self.link {
            Some(link) => link.current(),
            None => self.overlay.clone().map(|o| (o, self.caps)),
        }
    }

    /// Whether cards can be shown now.
    fn shows_cards(&self) -> bool {
        match &self.link {
            Some(link) => link.current().is_some_and(|(_, caps)| caps.cards),
            None => self.caps.cards,
        }
    }

    /// The notifier for hand-offs and reminders, wanted only while the
    /// overlay shows no cards.
    pub(super) fn cardless(&self) -> Option<Arc<dyn Notifier>> {
        let notifier = self.notifier.clone()?;
        Some(Arc::new(Cardless {
            notifier,
            shell: self.clone(),
        }))
    }
}

/// [`Shell::cardless`].
struct Cardless {
    notifier: Arc<dyn Notifier>,
    shell: Shell,
}

#[async_trait]
impl Notifier for Cardless {
    fn wanted(&self) -> bool {
        !self.shell.shows_cards() && self.notifier.wanted()
    }
    async fn notify(&self, title: &str, summary: &str, buttons: &[String]) -> Option<String> {
        self.notifier.notify(title, summary, buttons).await
    }
}
