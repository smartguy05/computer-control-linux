//! Desktop notifications with buttons (`notify-send --wait`): how a finished
//! background task reaches the user when the overlay cannot show cards.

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
        cmd.arg(title).arg(summary);
        let out = cmd.output().await.ok()?;
        let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!key.is_empty()).then_some(key)
    }
}
