//! Launch apps and open things, on the user's desktop or the back desk. The
//! platform comes in as [`AppLauncher`] and [`BackDesk`] trait objects.

use async_trait::async_trait;
use cc_core::traits::{AppLauncher, BackDesk, Tool, ToolOutput};
use cc_core::{CoreError, Result};
use std::sync::Arc;
use std::time::Duration;

/// Which desktop apps open on.
#[derive(Clone, Default)]
pub enum Target {
    /// The user's own desktop.
    #[default]
    Main,
    /// The back desk (background tasks): its own display and bus, and a fresh
    /// browser profile per task.
    Back(Arc<dyn BackDesk>),
}

/// `open_app`: launch an installed app by (spoken) name.
pub struct OpenApp {
    /// Lists, raises and launches the user's apps (also for the back desk: the
    /// apps installed are the same).
    pub launcher: Arc<dyn AppLauncher>,
    pub target: Target,
    /// The apps the user has hidden from the model. They are never launched on
    /// the back desk, where nothing could blur them.
    pub hidden: Option<Arc<cc_core::privacy::Policy>>,
}

#[async_trait]
impl Tool for OpenApp {
    fn name(&self) -> &'static str {
        "open_app"
    }
    fn usage(&self) -> &'static str {
        r#"launch an installed app by name, or bring it to the front if it is already open (faster and more reliable than clicking). args: {"name":"Calculator"}"#
    }
    /// On the user's desktop the app is for them to see (not run while the
    /// screen cannot be seen); the back desk is never locked with it.
    fn needs_screen(&self) -> bool {
        matches!(self.target, Target::Main)
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let name = args["name"]
            .as_str()
            .ok_or_else(|| CoreError::tool("open_app", "missing name"))?;
        let Some(entry) = self.launcher.find(name).await else {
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
            let new = desk.opens_new(Some(&entry)).await;
            desk.launch(&entry).await?;
            tokio::time::sleep(Duration::from_millis(2500)).await;
            return Ok(message(if new {
                format!("Launched {}", entry.name)
            } else {
                format!(
                    "Launched {}. It may have been open already: look at its window before typing.",
                    entry.name
                )
            }));
        }
        let open = self.launcher.activate(&entry).await;
        if open == Some(true) {
            tokio::time::sleep(Duration::from_millis(500)).await;
            return Ok(message(format!(
                "Switched to {}, which was already open",
                entry.name
            )));
        }
        let raises = self.launcher.focus_next().await;
        self.launcher.launch(&entry).await?;
        // Give the window time to appear before the next screenshot.
        tokio::time::sleep(Duration::from_millis(1200)).await;
        Ok(message(launched(
            &entry.name,
            raises && open == Some(false),
        )))
    }
}

fn message(message: String) -> ToolOutput {
    ToolOutput {
        message,
        ..Default::default()
    }
}

/// What the model is told after a launch. Without the overlay the shell may not
/// raise an app that was already running, or not say whether it was, so say how
/// to switch to it. `new`: it had no window, and its new one comes to the front.
/// `cc_core::action::risk` reads "Launched X" (nothing after it) as proof of
/// that: with other words every Enter after typing asks again.
fn launched(name: &str, new: bool) -> String {
    if new {
        format!("Launched {name}")
    } else {
        format!(
            "Launched {name}. If it was already open its window may stay behind: \
             press super, type its name and press return to switch to it."
        )
    }
}

/// What the model is told after `open`. `in_front`: its window has the
/// keyboard, which `cc_core::action::risk` reads from "Opened X" (nothing after
/// it) as above.
fn opened(target: &str, in_front: bool) -> String {
    if in_front {
        format!("Opened {target}")
    } else {
        format!("Opened {target}. Its window may stay behind another one: look before typing.")
    }
}

/// Why the config folder is never opened.
pub const PRIVATE: &str = "that is the assistant's settings folder, which only the user opens \
     (from the tray's Settings); it cannot be opened for you";

/// `open`: a file, folder or http(s) URL with the default handler.
pub struct Open {
    pub launcher: Arc<dyn AppLauncher>,
    pub target: Target,
}

fn is_web(target: &str) -> bool {
    target.starts_with("http://") || target.starts_with("https://")
}

/// Only local paths and web URLs; never `javascript:`, `file:` tricks or custom schemes.
pub fn allowed_target(target: &str) -> bool {
    is_web(target) || is_local(target)
}

/// An absolute path, or one in the home folder (`~/`, and on Windows `~\`, the
/// prefixes `expand_home` takes). On Windows that is a drive path (`C:\…`):
/// `\foo` is relative to the current drive, and network shares (`\\server\…`,
/// also `\\?\` forms) are refused so opening a file never reaches another machine.
fn is_local(target: &str) -> bool {
    if target.starts_with("~/") || (cfg!(windows) && target.starts_with("~\\")) {
        return true;
    }
    if cfg!(windows) && (target.starts_with("\\\\") || target.starts_with("//")) {
        return false;
    }
    std::path::Path::new(target).is_absolute()
}

#[async_trait]
impl Tool for Open {
    fn name(&self) -> &'static str {
        "open"
    }
    fn usage(&self) -> &'static str {
        r#"open a file, folder or web URL with the default app, only when the user asks to open or see it (not to look something up). args: {"target":"https://example.com" | "~/Documents"}"#
    }
    /// As for `open_app`: what opens on the user's desktop is for them to see.
    fn needs_screen(&self) -> bool {
        matches!(self.target, Target::Main)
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
        // The settings are the user's: never opened (to read or edit) for the model.
        if !is_web(target)
            && cc_core::settings::guard::is_private_path(&cc_core::config::expand_home(target))
        {
            return Err(CoreError::tool("open", PRIVATE));
        }
        if let Target::Back(desk) = &self.target {
            let mut in_front = true;
            if is_web(target) {
                // A browser that is open gets a tab, wherever its window is.
                in_front = desk.opens_new(None).await;
                desk.open_browser(Some(target)).await?;
            } else {
                // So does a saved page.
                if cc_core::traits::is_page_file(std::path::Path::new(target)) {
                    in_front = desk.opens_new(None).await;
                }
                desk.open(target).await?;
            }
            tokio::time::sleep(Duration::from_millis(2500)).await;
            return Ok(message(opened(target, in_front)));
        }
        let path = cc_core::config::expand_home(target);
        let raises = self.launcher.focus_next().await;
        self.launcher.open(&path).await?;
        tokio::time::sleep(Duration::from_millis(800)).await;
        Ok(message(opened(target, raises)))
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
        assert!(!allowed_target("file:///etc/passwd"));
        assert!(!allowed_target("Documents"));
    }

    #[cfg(unix)]
    #[test]
    fn unix_targets_are_absolute_or_tilde_slash() {
        assert!(allowed_target("/home/u/Report.pdf"));
        assert!(allowed_target("//srv/x"));
        // A backslash is a file name character on unix.
        assert!(!allowed_target("~\\Documents"));
        assert!(!allowed_target("C:\\Users\\u"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_targets_are_drive_paths_or_tilde() {
        assert!(allowed_target(r"C:\Users\u\Documents\report.docx"));
        assert!(allowed_target("C:/Users/u"));
        assert!(allowed_target(r"~\Documents"));
        assert!(allowed_target("~/Documents"));
        // Not absolute: resolved against the current drive or folder.
        assert!(!allowed_target("/foo"));
        assert!(!allowed_target(r"C:foo"));
        // Network shares would reach out to another machine.
        assert!(!allowed_target(r"\\server\share\x"));
        assert!(!allowed_target("//server/share/x"));
        assert!(!allowed_target(r"\\?\C:\x"));
    }
}
