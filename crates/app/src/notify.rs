//! Desktop notifications with buttons (`notify-send --wait`): how a finished
//! background task reaches the user when the overlay cannot show cards, and
//! the end of a download always.

use async_trait::async_trait;
use cc_assistant::Notifier;

/// `notify-send`, which prints the chosen button's key.
pub struct NotifySend;

#[async_trait]
impl Notifier for NotifySend {
    async fn notify(&self, title: &str, summary: &str, buttons: &[String]) -> Option<String> {
        let mut cmd = tokio::process::Command::new("notify-send");
        cmd.arg("--app-name=Juniper").arg("--wait");
        for b in buttons {
            cmd.arg(format!("--action={b}"));
        }
        // Whatever a title begins with, it is no option.
        cmd.arg("--").arg(title).arg(summary);
        let out = cmd.output().await.ok()?;
        let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!key.is_empty()).then_some(key)
    }
}
