//! Tray icon (StatusNotifierItem). Ubuntu shows it via the AppIndicator extension.

use crate::{StopSource, UiCommand};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc::UnboundedSender;

#[derive(Clone)]
struct Tray {
    commands: UnboundedSender<UiCommand>,
    /// Whether a tray host shows the icon.
    online: Arc<AtomicBool>,
}

impl Tray {
    fn send(&self, c: UiCommand) {
        let _ = self.commands.send(c);
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "cclinux".into()
    }
    fn title(&self) -> String {
        "Computer Control".into()
    }
    fn icon_name(&self) -> String {
        "audio-input-microphone-symbolic".into()
    }
    /// A tray host came (back): the icon is registered with it again.
    fn watcher_online(&self) {
        tracing::info!("tray icon: a tray host is there");
        self.online.store(true, Ordering::SeqCst);
    }
    /// None is there, or it went (the lock screen turns extensions off, the
    /// shell restarts): keep waiting for the next.
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.online.store(false, Ordering::SeqCst);
        true
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(UiCommand::ShowPanel);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let item = |label: &str, icon: &str, cmd: UiCommand| -> ksni::MenuItem<Self> {
            StandardItem {
                label: label.into(),
                icon_name: icon.into(),
                activate: Box::new(move |t: &mut Self| t.send(cmd.clone())),
                ..Default::default()
            }
            .into()
        };
        vec![
            item("Show panel", "view-restore-symbolic", UiCommand::ShowPanel),
            item("Settings…", "emblem-system-symbolic", UiCommand::Settings),
            item(
                "Talk",
                "audio-input-microphone-symbolic",
                UiCommand::ToggleVoice,
            ),
            item(
                "Stop",
                "process-stop-symbolic",
                UiCommand::StopFrom(StopSource::Tray),
            ),
            ksni::MenuItem::Separator,
            item("Quit", "application-exit-symbolic", UiCommand::Quit),
        ]
    }
}

/// Tries to reach the session bus, and between them.
const TRIES: u32 = 6;
const PAUSE: std::time::Duration = std::time::Duration::from_secs(3);

/// Start the tray on the current Tokio runtime. The tray host (the AppIndicator
/// extension) may come later, go (the lock screen) and come back: the icon is
/// registered each time its name appears on the bus, with no polling. `online`
/// says whether a tray host shows it now.
pub async fn spawn(commands: UnboundedSender<UiCommand>, online: Arc<AtomicBool>) {
    use ksni::TrayMethods;
    let tray = Tray {
        commands,
        online: online.clone(),
    };
    let attempt = || {
        // Said to be offline while it starts, when no host is there.
        online.store(true, Ordering::SeqCst);
        tray.clone().assume_sni_available(true).spawn()
    };
    let waiting = match cc_core::retry::until_ok(TRIES, PAUSE, attempt).await {
        Ok(handle) => handle,
        Err(e) => {
            online.store(false, Ordering::SeqCst);
            tracing::warn!("tray icon unavailable: {e}");
            return;
        }
    };
    if online.load(Ordering::SeqCst) {
        std::mem::forget(waiting);
        return;
    }
    tracing::info!("tray icon: no tray host yet (the AppIndicator extension); waiting for it");
    // A host that came between the first try and the watch would be missed: one
    // more look, which registers only where a host is there.
    tokio::spawn(async move {
        tokio::time::sleep(PAUSE).await;
        if !online.load(Ordering::SeqCst)
            && let Ok(handle) = tray.spawn().await
        {
            waiting.shutdown().await;
            online.store(true, Ordering::SeqCst);
            std::mem::forget(handle);
        } else {
            std::mem::forget(waiting);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksni::Tray as _;

    #[test]
    fn its_stop_says_it_came_from_the_tray() {
        let (commands, mut sent) = tokio::sync::mpsc::unbounded_channel();
        let mut tray = Tray {
            commands,
            online: Arc::default(),
        };
        for item in tray.menu() {
            if let ksni::MenuItem::Standard(i) = item
                && i.label == "Stop"
            {
                (i.activate)(&mut tray);
            }
        }
        assert_eq!(
            sent.try_recv().ok(),
            Some(UiCommand::StopFrom(StopSource::Tray))
        );
    }
}
