//! Launch apps and open things, on the user's desktop or the back desk. The
//! platform comes in as [`AppLauncher`] and [`BackDesk`] trait objects.

use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{AppLauncher, BackDesk, Tool, ToolOutput};
use std::sync::Arc;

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
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let _ = (args, &self.launcher, &self.target, &self.hidden);
        todo!("C3: find with AppLauncher::find, launch on the back desk or raise/launch here")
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
pub struct Open {
    pub launcher: Arc<dyn AppLauncher>,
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
        let _ = (args, &self.launcher, &self.target);
        todo!("C3: web pages to the back desk's browser, the rest through AppLauncher::open")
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
