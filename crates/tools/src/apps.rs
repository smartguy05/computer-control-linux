//! Launch apps and open things.

use async_trait::async_trait;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};
use cc_desktop::apps;
use cc_desktop::backdesk::{BackDesk, browser};
use cc_desktop::shell::focus;
use std::sync::Arc;

/// Which desktop apps open on.
#[derive(Clone, Default)]
pub enum Target {
    /// The user's own desktop.
    #[default]
    Main,
    /// The back desk (background tasks): its own display and bus, and a fresh
    /// browser profile per task.
    Back(Arc<BackDesk>),
}

/// `open_app`: launch an installed app by (spoken) name.
#[derive(Default)]
pub struct OpenApp {
    pub target: Target,
    /// The apps the user has hidden from the model. They are never launched on
    /// the back desk, where nothing could blur them.
    pub hidden: Option<Arc<cc_core::privacy::Policy>>,
}

/// Launch `entry` on the back desk. Chrome gets the task's fresh profile.
async fn launch_back(desk: &BackDesk, entry: &apps::DesktopEntry) -> Result<()> {
    if browser::is_chrome(&entry.id) || browser::is_chrome(&entry.name) {
        return desk.open_browser(None).await;
    }
    let mut cmd = desk.command("gio").await?;
    cmd.arg("launch").arg(&entry.path);
    gio(cmd, &entry.name).await
}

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

/// Open a URL or path on the back desk: web pages in the task's Chrome.
async fn open_back(desk: &BackDesk, target: &str) -> Result<()> {
    if target.starts_with("http://") || target.starts_with("https://") {
        return desk.open_browser(Some(target)).await;
    }
    let mut cmd = desk.command("gio").await?;
    cmd.arg("open").arg(cc_core::config::expand_home(target));
    gio(cmd, target).await
}

#[async_trait]
impl Tool for OpenApp {
    fn name(&self) -> &'static str {
        "open_app"
    }
    fn usage(&self) -> &'static str {
        r#"launch an installed app by name, or bring it to the front if it is already open (faster and more reliable than clicking). args: {"name":"Calculator"}"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let name = args["name"]
            .as_str()
            .ok_or_else(|| CoreError::tool("open_app", "missing name"))?;
        let entries = tokio::task::spawn_blocking(apps::installed)
            .await
            .unwrap_or_default();
        let Some(entry) = apps::find_best(&entries, name) else {
            return Err(CoreError::tool(
                "open_app",
                format!("no installed app matches `{name}`"),
            ));
        };
        if let Target::Back(desk) = &self.target {
            if self
                .hidden
                .as_ref()
                .is_some_and(|p| p.is_sensitive(&entry.id))
            {
                return Err(CoreError::tool(
                    "open_app",
                    format!(
                        "{} is hidden by the user and cannot be used in the background",
                        entry.name
                    ),
                ));
            }
            launch_back(desk, entry).await?;
            tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
            return Ok(ToolOutput {
                message: format!("Launched {}", entry.name),
                ..Default::default()
            });
        }
        if focus::activate_app(&entry.id).await == Some(true) {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            return Ok(ToolOutput {
                message: format!("Switched to {}, which was already open", entry.name),
                ..Default::default()
            });
        }
        let raises = focus::focus_next().await;
        apps::launch(entry).await?;
        // Give the window time to appear before the next screenshot.
        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
        Ok(ToolOutput {
            message: launched(&entry.name, raises),
            ..Default::default()
        })
    }
}

/// What the model is told after a launch. Without the overlay the shell may not
/// raise an app that was already running, so say how to switch to it.
fn launched(name: &str, raises: bool) -> String {
    if raises {
        format!("Launched {name}")
    } else {
        format!(
            "Launched {name}. If it was already open its window may stay behind: \
             press super, type its name and press return to switch to it."
        )
    }
}

/// `open`: a file, folder or http(s) URL with the default handler.
#[derive(Default)]
pub struct Open {
    pub target: Target,
}

/// Only local paths and web URLs; never `javascript:`, `file:` tricks or custom schemes.
pub fn allowed_target(target: &str) -> bool {
    target.starts_with("https://")
        || target.starts_with("http://")
        || target.starts_with('/')
        || target.starts_with("~/")
}

#[async_trait]
impl Tool for Open {
    fn name(&self) -> &'static str {
        "open"
    }
    fn usage(&self) -> &'static str {
        r#"open a file, folder or web URL with the default app, only when the user asks to open or see it (not to look something up). args: {"target":"https://example.com" | "~/Documents"}"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let target = args["target"]
            .as_str()
            .ok_or_else(|| CoreError::tool("open", "missing target"))?;
        if !allowed_target(target) {
            return Err(CoreError::tool(
                "open",
                "only http(s) URLs and absolute or ~/ paths are allowed",
            ));
        }
        if let Target::Back(desk) = &self.target {
            open_back(desk, target).await?;
            tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
            return Ok(ToolOutput {
                message: format!("Opened {target}"),
                ..Default::default()
            });
        }
        let path = cc_core::config::expand_home(target);
        focus::focus_next().await;
        apps::open_path(&path).await?;
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        Ok(ToolOutput {
            message: format!("Opened {target}"),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_message_explains_switching_without_the_overlay() {
        assert_eq!(launched("Files", true), "Launched Files");
        assert!(launched("Files", false).contains("press super"));
    }

    #[test]
    fn filters_targets() {
        assert!(allowed_target("https://ubuntu.com"));
        assert!(allowed_target("~/Documents"));
        assert!(!allowed_target("javascript:alert(1)"));
        assert!(!allowed_target("ftp://x"));
    }
}
