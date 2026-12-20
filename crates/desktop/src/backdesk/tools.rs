//! [`cc_core::traits::BackDesk`] for the back desk, so tools and the
//! background hub need no platform crate.

use super::{BackDesktop, browser};
use async_trait::async_trait;
use cc_core::traits::AppEntry;
use cc_core::{CoreError, Result};
use std::path::Path;

/// Run `gio launch|open` until it exits (once the app has started). Its output
/// goes to the back desk's `apps.log`: the app inherits it, so it is never piped.
async fn gio(mut cmd: tokio::process::Command, what: &str) -> Result<()> {
    let status = cmd
        .status()
        .await
        .map_err(|e| CoreError::Desktop(format!("could not run gio: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(CoreError::Desktop(format!("could not open {what}")))
    }
}

#[async_trait]
impl cc_core::traits::BackDesk for BackDesktop {
    async fn open_browser(&self, url: Option<&str>) -> Result<()> {
        self.desk().open_browser(url).await
    }

    async fn open(&self, path: &Path) -> Result<()> {
        let mut cmd = self.desk().command("gio").await?;
        cmd.arg("open").arg(path);
        // Said as the model wrote it: `~/Documents`, not the expanded path.
        let what = match cc_core::home::home_dir() {
            Some(home) => cc_core::home::collapse_home(path, &home),
            None => path.display().to_string(),
        };
        gio(cmd, &what).await
    }

    /// Chrome gets the task's fresh profile; other apps go through `gio launch`.
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        if browser::is_chrome(&app.id) || browser::is_chrome(&app.name) {
            return self.desk().open_browser(None).await;
        }
        let mut cmd = self.desk().command("gio").await?;
        cmd.arg("launch").arg(&app.path);
        gio(cmd, &app.name).await
    }

    async fn current_url(&self) -> Option<String> {
        self.desk().current_url().await
    }

    async fn begin_task(&self) {
        self.desk().begin_task().await
    }

    fn finish_task(&self) {
        self.desk().finish_task()
    }

    async fn release_task(&self) {
        self.desk().release_task().await
    }
}
