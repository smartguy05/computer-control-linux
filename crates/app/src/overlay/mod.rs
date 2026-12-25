//! The GNOME Shell overlay extension as cclinux's [`OverlaySink`] (D-Bus,
//! `dev.cclinux.Overlay1`), what its protocol version can show, and its signals
//! as commands.
//!
//! Every `UiEvent` goes through `cc_assistant::overlay::forward_linked`. While
//! the overlay is running it gets the status, captions, highlights and review
//! cards, and the GTK panel is an optional history window. While it is not
//! (not installed, the lock screen, the shell starting) everything goes to the
//! panel; [`run`] connects it each time it appears.

mod keep;

use async_trait::async_trait;
use cc_assistant::overlay::Connected;
use cc_assistant::{OverlayCaps, OverlayLink, OverlaySink, StopSource, UiCommand};
use cc_core::session::Decision;
use cc_core::{CoreError, Result};
use cc_desktop::shell::overlay::{
    CARDS_VERSION, MARKS_VERSION, Overlay, OverlaySignal, PRIVACY_VERSION, SERVICE,
};
use cc_desktop::shell::watch;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::AbortHandle;

/// What an extension of this protocol version can show (`CARDS_VERSION` and
/// the rest in `cc_desktop::shell::overlay`).
pub fn caps(version: u32) -> OverlayCaps {
    OverlayCaps {
        cards: version >= CARDS_VERSION,
        marks: version >= MARKS_VERSION,
        privacy: version >= PRIVACY_VERSION,
    }
}

/// What a signal from the overlay means for the app.
pub fn command(signal: OverlaySignal) -> Option<UiCommand> {
    Some(match signal {
        OverlaySignal::Stop => UiCommand::StopFrom(StopSource::Button),
        OverlaySignal::Talk => UiCommand::ToggleVoice,
        OverlaySignal::Text(t) if !t.trim().is_empty() => UiCommand::Submit(t),
        OverlaySignal::Text(_) => return None,
        OverlaySignal::OpenHistory => UiCommand::ShowPanel,
        OverlaySignal::CardResult { id, button } => UiCommand::Card { id, button },
        OverlaySignal::BackgroundClicked => UiCommand::PeekBackground,
        OverlaySignal::Privacy {
            app,
            action,
            seconds,
        } => UiCommand::Privacy {
            app,
            action,
            seconds,
        },
        OverlaySignal::Decided { id, decision } => UiCommand::Confirm {
            id,
            decision: match decision.as_str() {
                "run" => Decision::Run,
                "skip" => Decision::Skip,
                _ => Decision::Stop,
            },
        },
    })
}

/// The extension over D-Bus.
pub struct DbusOverlay(pub Overlay);

fn dbus(r: zbus::Result<()>) -> Result<()> {
    r.map_err(|e| CoreError::Desktop(e.to_string()))
}

#[async_trait]
impl OverlaySink for DbusOverlay {
    async fn set_state(&self, state: &str) -> Result<()> {
        dbus(self.0.proxy.set_state(state).await)
    }
    async fn caption(&self, role: &str, text: &str) -> Result<()> {
        dbus(self.0.proxy.caption(role, text).await)
    }
    async fn highlight(&self, x: f64, y: f64, width: f64, height: f64, label: &str) -> Result<()> {
        dbus(self.0.proxy.highlight(x, y, width, height, label).await)
    }
    async fn pointer(&self, x: f64, y: f64) -> Result<()> {
        dbus(self.0.proxy.pointer(x, y).await)
    }
    async fn clear_annotations(&self) -> Result<()> {
        dbus(self.0.proxy.clear_annotations().await)
    }
    async fn review(&self, id: u64, title: &str, detail: &str, seconds: u32) -> Result<()> {
        dbus(self.0.proxy.review(id, title, detail, seconds).await)
    }
    async fn ask(&self, id: u64, title: &str, detail: &str) -> Result<()> {
        dbus(self.0.proxy.ask(id, title, detail).await)
    }
    async fn dismiss(&self, id: u64) -> Result<()> {
        dbus(self.0.proxy.dismiss(id).await)
    }
    async fn show_entry(&self) -> Result<()> {
        dbus(self.0.proxy.show_entry().await)
    }
    async fn card(&self, id: u64, title: &str, detail: &str, buttons: &[String]) -> Result<()> {
        let b: Vec<&str> = buttons.iter().map(String::as_str).collect();
        dbus(self.0.proxy.card(id, title, detail, &b).await)
    }
    async fn set_background(&self, count: u32) -> Result<()> {
        dbus(self.0.proxy.set_background(count, "").await)
    }
    /// The chip's words ("1 background task needs you"): `SetBackground` has
    /// taken them since protocol v3.
    async fn set_background_text(&self, count: u32, text: &str) -> Result<()> {
        dbus(self.0.proxy.set_background(count, text).await)
    }
    async fn annotate(&self, shapes_json: &str) -> Result<()> {
        dbus(self.0.proxy.annotate(shapes_json).await)
    }
    async fn show_image(&self, id: u64, path: &str, title: &str) -> Result<()> {
        dbus(self.0.proxy.show_image(id, path, title).await)
    }
    async fn set_privacy(&self, apps_json: &str) -> Result<()> {
        dbus(self.0.proxy.set_privacy(apps_json).await)
    }
}

/// Longest a connection may take: one that hangs is tried again (`keep`).
const PATIENCE: Duration = Duration::from_millis(1500);

/// Keep `link` connected to the extension whenever it runs (`keep`): its signals
/// become commands. Ends with the session bus.
pub async fn run(link: OverlayLink, commands: UnboundedSender<UiCommand>) {
    let owners = async {
        let conn = zbus::Connection::session().await?;
        Ok::<_, anyhow::Error>(watch::owners(&conn, SERVICE).await?)
    };
    let owners = match owners.await {
        Ok(owners) => owners,
        Err(e) => return tracing::warn!("the overlay is not watched for: {e:#}"),
    };
    // The last connection's signals, let go with it: else each would come twice.
    let signals: Arc<Mutex<Option<AbortHandle>>> = Arc::default();
    keep::keep_connected(owners, link, || {
        let (commands, signals) = (commands.clone(), signals.clone());
        async move {
            if let Some(last) = signals.lock().unwrap().take() {
                last.abort();
            }
            let (there, task) = tokio::time::timeout(PATIENCE, connect(commands))
                .await
                .ok()
                .flatten()?;
            *signals.lock().unwrap() = Some(task);
            Some(there)
        }
    })
    .await;
}

/// The running extension, listened to; `None` when it does not answer.
async fn connect(commands: UnboundedSender<UiCommand>) -> Option<(Connected, AbortHandle)> {
    let overlay = Overlay::connect().await?;
    let mut rx = overlay
        .signals()
        .await
        .map_err(|e| tracing::warn!("overlay signals: {e}"))
        .ok()?;
    let task = tokio::spawn(async move {
        while let Some(s) = rx.recv().await {
            if let Some(c) = command(s) {
                let _ = commands.send(c);
            }
        }
    });
    let caps = caps(overlay.version);
    let sink: Arc<dyn OverlaySink> = Arc::new(DbusOverlay(overlay));
    Some(((sink, caps), task.abort_handle()))
}

/// Wait up to `patience` for the overlay; whether it is there.
pub async fn there_within(link: &OverlayLink, patience: Duration) -> bool {
    let mut changes = link.changes();
    let there = changes.wait_for(Option::is_some);
    tokio::time::timeout(patience, there).await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_version_says_what_the_overlay_can_show() {
        assert_eq!(caps(0), OverlayCaps::default(), "no overlay");
        assert_eq!(caps(2), OverlayCaps::default());
        assert_eq!(
            caps(3),
            OverlayCaps {
                cards: true,
                ..OverlayCaps::default()
            }
        );
        assert_eq!(
            caps(4),
            OverlayCaps {
                cards: true,
                marks: true,
                privacy: false
            }
        );
        let all = OverlayCaps {
            cards: true,
            marks: true,
            privacy: true,
        };
        assert_eq!(caps(5), all);
        assert_eq!(caps(6), all);
    }

    #[test]
    fn signals_become_commands() {
        // The pill's button, and Esc twice.
        assert_eq!(
            command(OverlaySignal::Stop),
            Some(UiCommand::StopFrom(cc_assistant::StopSource::Button))
        );
        assert_eq!(
            command(OverlaySignal::Decided {
                id: 3,
                decision: "skip".into()
            }),
            Some(UiCommand::Confirm {
                id: 3,
                decision: Decision::Skip
            })
        );
        assert_eq!(command(OverlaySignal::Text("  ".into())), None);
        assert_eq!(
            command(OverlaySignal::CardResult {
                id: 5,
                button: "show".into()
            }),
            Some(UiCommand::Card {
                id: 5,
                button: "show".into()
            })
        );
        assert_eq!(
            command(OverlaySignal::BackgroundClicked),
            Some(UiCommand::PeekBackground)
        );
        assert_eq!(
            command(OverlaySignal::Text("open files".into())),
            Some(UiCommand::Submit("open files".into()))
        );
    }
}
