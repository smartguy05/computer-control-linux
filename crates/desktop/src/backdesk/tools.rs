//! [`cc_core::traits::BackDesk`] for the back desk, so tools and the
//! background hub need no platform crate.

use super::{BackDesktop, browser};
use async_trait::async_trait;
use cc_core::traits::AppEntry;
use cc_core::{CoreError, Result};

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

/// `gio open` on `target` with `~` expanded; a failure names `target` as the
/// model wrote it (`~/Documents/`, not the expanded path).
async fn gio_open(mut cmd: tokio::process::Command, target: &str) -> Result<()> {
    cmd.arg("open").arg(cc_core::config::expand_home(target));
    gio(cmd, target).await
}

/// Apps that open as the task's own Chrome.
fn is_browser(app: &AppEntry) -> bool {
    browser::is_chrome(&app.id) || browser::is_chrome(&app.name)
}

#[async_trait]
impl cc_core::traits::BackDesk for BackDesktop {
    async fn open_browser(&self, url: Option<&str>) -> Result<()> {
        self.desk().open_browser(url).await
    }

    async fn open(&self, target: &str) -> Result<()> {
        gio_open(self.desk().command("gio").await?, target).await
    }

    /// Chrome gets the task's fresh profile; other apps go through `gio launch`.
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        if is_browser(app) {
            return self.desk().open_browser(None).await;
        }
        self.desk().note_launch(&app.id).await?;
        let mut cmd = self.desk().command("gio").await?;
        cmd.arg("launch").arg(&app.path);
        gio(cmd, &app.name).await
    }

    async fn opens_new(&self, app: Option<&AppEntry>) -> bool {
        match app.filter(|a| !is_browser(a)) {
            Some(app) => self.desk().is_new(&app.id).await,
            None => self.desk().browser_is_new(),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A failing `gio open` names the target as the model wrote it: not
    /// shortened to `~`, trailing slash kept.
    #[tokio::test]
    async fn a_failed_open_names_the_target_as_written() {
        let in_home = cc_core::config::expand_home("~/Report.pdf");
        let in_home = in_home.to_str().unwrap().to_string();
        for target in [in_home.as_str(), "~/Documents/", "/tmp/x"] {
            let err = gio_open(tokio::process::Command::new("false"), target)
                .await
                .unwrap_err();
            assert_eq!(err.to_string(), format!("desktop: could not open {target}"));
        }
    }
}
