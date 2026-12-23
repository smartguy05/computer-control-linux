//! Unsent drafts (airglide's "email the chart" flow): we write an `.eml` with
//! `X-Unsent: 1` and open it, so the mail app shows a draft. Nothing is ever sent.

mod eml;

pub use eml::build_eml;

use crate::registry::file_stem;
use async_trait::async_trait;
use cc_core::traits::{AppLauncher, Tool, ToolOutput};
use cc_core::{CoreError, Result};
use std::path::PathBuf;
use std::sync::Arc;

pub struct DraftEmail {
    pub dir: PathBuf,
    /// Opens the saved draft in the default mail app.
    pub launcher: Arc<dyn AppLauncher>,
}

#[async_trait]
impl Tool for DraftEmail {
    fn name(&self) -> &'static str {
        "draft_email"
    }
    fn usage(&self) -> &'static str {
        r#"save an UNSENT email draft (.eml) and open it in the mail app. args: {"to":"a@b.com","subject":"…","body":"…","attachments":["/path/chart.png"]}"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let get = |k: &str| args[k].as_str().unwrap_or("").to_string();
        let attachments: Vec<PathBuf> = args["attachments"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .map(cc_core::config::expand_home)
                    .collect()
            })
            .unwrap_or_default();
        let mut files = Vec::new();
        for path in &attachments {
            if cc_core::settings::guard::is_private_path(path) {
                return Err(CoreError::tool(
                    "draft_email",
                    "the assistant's settings cannot be attached",
                ));
            }
            let data = std::fs::read(path)
                .map_err(|e| CoreError::tool("draft_email", format!("{}: {e}", path.display())))?;
            files.push((
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".into()),
                data,
            ));
        }
        let eml = build_eml(&get("to"), &get("subject"), &get("body"), &files);
        std::fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(format!("{}.eml", file_stem(&get("subject"))));
        std::fs::write(&path, eml)?;
        if let Err(e) = self.launcher.open(&path).await {
            tracing::warn!("could not open draft: {e}");
        }
        Ok(ToolOutput {
            message: format!("Saved an unsent draft at {}", path.display()),
            files: vec![path],
            ..Default::default()
        })
    }
}
