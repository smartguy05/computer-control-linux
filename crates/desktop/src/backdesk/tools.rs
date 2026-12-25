//! [`cc_core::traits::BackDesk`] for the back desk, so tools and the
//! background hub need no platform crate.

use super::BackDesktop;
use super::accounts::{self, Opens};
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

/// Why something is not opened here, for the model.
fn signed_in(what: &str) -> CoreError {
    CoreError::Desktop(format!(
        "{what} is where the user may be signed in, so it cannot be opened in the background: \
         do without it, or hand off saying it has to be done on their screen"
    ))
}

#[async_trait]
impl cc_core::traits::BackDesk for BackDesktop {
    async fn open_browser(&self, url: Option<&str>) -> Result<()> {
        self.desk().open_browser(url).await
    }

    async fn open(&self, target: &str) -> Result<()> {
        let path = cc_core::config::expand_home(target);
        match accounts::file(&path).await {
            Opens::OwnBrowser => self.desk().open_browser(path.to_str()).await,
            Opens::Refused => Err(signed_in(target)),
            Opens::AsItIs => gio_open(self.desk().command("gio").await?, target).await,
        }
    }

    /// Any browser is the task's own Chrome, on its fresh profile; apps that hold
    /// his accounts are refused ([`accounts`]); others go through `gio launch`.
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        match accounts::app(app) {
            Opens::OwnBrowser => return self.desk().open_browser(None).await,
            Opens::Refused => return Err(signed_in(&app.name)),
            Opens::AsItIs => {}
        }
        self.desk().note_launch(&app.id).await?;
        let mut cmd = self.desk().command("gio").await?;
        cmd.arg("launch").arg(&app.path);
        gio(cmd, &app.name).await
    }

    async fn opens_new(&self, app: Option<&AppEntry>) -> bool {
        match app.filter(|a| accounts::app(a) != Opens::OwnBrowser) {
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

    /// Refused before anything starts: no back desk is needed to say so.
    #[tokio::test]
    async fn his_mail_app_is_refused() {
        use super::super::{BackDesk, BackDeskOptions};
        use cc_core::traits::BackDesk as _;
        let dir = std::env::temp_dir().join(format!("cclinux-refused-{}", std::process::id()));
        let desk = BackDesk::new(BackDeskOptions::default(), dir.clone());
        let desktop = BackDesktop::new(desk.clone(), 1280, 70);
        let mail = AppEntry {
            id: "thunderbird.desktop".into(),
            path: "/nonexistent/thunderbird.desktop".into(),
            name: "Thunderbird Mail".into(),
            generic_name: None,
            keywords: vec![],
        };
        let e = desktop.launch(&mail).await.unwrap_err().to_string();
        assert!(
            e.contains("Thunderbird Mail") && e.contains("signed in"),
            "{e}"
        );
        assert!(desktop.open("~/letter.eml").await.is_err());
        assert!(!desk.is_running() && !dir.exists(), "nothing was started");
    }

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
