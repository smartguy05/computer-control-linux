//! Tray icon (StatusNotifierItem). Ubuntu shows it via the AppIndicator extension.

use crate::UiCommand;
use tokio::sync::mpsc::UnboundedSender;

struct Tray {
    commands: UnboundedSender<UiCommand>,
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
            item("Stop", "process-stop-symbolic", UiCommand::StopAll),
            ksni::MenuItem::Separator,
            item("Quit", "application-exit-symbolic", UiCommand::Quit),
        ]
    }
}

/// The tray host (the AppIndicator extension) loads after the shell starts, which at
/// login is after us.
const TRIES: u32 = 6;
const PAUSE: std::time::Duration = std::time::Duration::from_secs(3);

/// Start the tray on the current Tokio runtime. Failure (no StatusNotifier host) is not fatal.
pub async fn spawn(commands: UnboundedSender<UiCommand>) {
    use ksni::TrayMethods;
    let attempt = || {
        Tray {
            commands: commands.clone(),
        }
        .spawn()
    };
    match cc_core::retry::until_ok(TRIES, PAUSE, attempt).await {
        Ok(handle) => std::mem::forget(handle),
        Err(e) => tracing::warn!("tray icon unavailable (enable the AppIndicator extension): {e}"),
    }
}
