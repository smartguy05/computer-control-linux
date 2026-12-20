//! Bridge between the app and the GNOME Shell overlay extension.
//!
//! Every [`UiEvent`] goes through here. When the overlay is running it gets the
//! status, captions, highlights and review cards, and the GTK panel becomes an
//! optional history window. Without the extension everything goes to the panel.

mod bridge;

pub use bridge::{Bridge, Call};

use cc_core::session::Decision;
use cc_desktop::shell::overlay::{Overlay, OverlaySignal};
use cc_ui::{UiCommand, UiEvent};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc::UnboundedSender;

/// What an extension of this protocol version can show (`CARDS_VERSION` and
/// the rest in `cc_desktop::shell::overlay`).
// TEMPORARY (red phase of C5): used once the bridge moves to cc-assistant.
#[cfg_attr(not(test), allow(dead_code))]
pub fn caps(version: u32) -> cc_assistant::OverlayCaps {
    let _ = version;
    todo!("C5: fill OverlayCaps from the D-Bus version")
}

/// What a signal from the overlay means for the app.
pub fn command(signal: OverlaySignal) -> Option<UiCommand> {
    Some(match signal {
        OverlaySignal::Stop => UiCommand::StopAll,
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

async fn apply(o: &Overlay, call: Call) -> zbus::Result<()> {
    let p = &o.proxy;
    match call {
        Call::State(s) => p.set_state(s).await,
        Call::Caption(role, text) => p.caption(role, &text).await,
        Call::Highlight(x, y, w, h, label) => p.highlight(x, y, w, h, &label).await,
        Call::Pointer(x, y) => p.pointer(x, y).await,
        Call::Clear => p.clear_annotations().await,
        Call::Review(id, title, detail, secs) => p.review(id, &title, &detail, secs).await,
        Call::Ask(id, title, detail) => p.ask(id, &title, &detail).await,
        Call::Dismiss(id) => p.dismiss(id).await,
        Call::ShowEntry => p.show_entry().await,
        Call::Card(id, title, detail, buttons) => {
            let b: Vec<&str> = buttons.iter().map(String::as_str).collect();
            p.card(id, &title, &detail, &b).await
        }
        Call::Background(n) => p.set_background(n, "").await,
        Call::Annotate(shapes) => p.annotate(&shapes).await,
        Call::Image(id, path, title) => p.show_image(id, &path, &title).await,
        Call::Privacy(json) => p.set_privacy(&json).await,
    }
}

/// Set when the overlay is connected (the hotkey then skips showing the panel).
pub type Active = Arc<AtomicBool>;

/// Forward `events` to the overlay (if any) and the GTK panel; overlay signals
/// become commands.
pub async fn run(
    overlay: Option<Overlay>,
    active: Active,
    events: async_channel::Receiver<UiEvent>,
    panel: async_channel::Sender<UiEvent>,
    commands: UnboundedSender<UiCommand>,
) {
    if let Some(o) = &overlay {
        active.store(true, Ordering::SeqCst);
        match o.signals().await {
            Ok(mut rx) => {
                let commands = commands.clone();
                tokio::spawn(async move {
                    while let Some(s) = rx.recv().await {
                        if let Some(c) = command(s) {
                            let _ = commands.send(c);
                        }
                    }
                });
            }
            Err(e) => tracing::warn!("overlay signals: {e}"),
        }
    }
    let mut bridge = Bridge::new(overlay.as_ref().map_or(0, |o| o.version));
    while let Ok(event) = events.recv().await {
        let to_panel = match &overlay {
            Some(o) => {
                for call in bridge.map(&event) {
                    if let Err(e) = apply(o, call).await {
                        tracing::debug!("overlay call failed: {e}");
                    }
                }
                Bridge::panel_wants(&event)
            }
            None => true,
        };
        if to_panel && panel.send(event).await.is_err() {
            break;
        }
    }
    panel.close();
}

/// Ask the overlay to open its text box (hotkey with voice off).
pub async fn show_entry(o: &Overlay) {
    let _ = apply(o, Call::ShowEntry).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_version_says_what_the_overlay_can_show() {
        use cc_assistant::OverlayCaps;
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
        assert_eq!(command(OverlaySignal::Stop), Some(UiCommand::StopAll));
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
