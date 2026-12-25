//! `hand_off`: how a background task gives its result to the user.
//!
//! The tool ends the task. It fills in what the model left out while the back
//! desk is still up (the page the browser shows, a final screenshot) and passes
//! the result to the app, which shows the card, speaks the summary and writes
//! the report page ([`report`]).

pub mod report;
pub mod result;

use async_trait::async_trait;
use cc_core::home::HisFolders;
use cc_core::traits::{BackDesk, Tool, ToolOutput};
use cc_core::{CoreError, Result};
use serde::Deserialize;
use std::sync::Arc;

/// Receives the hand-off. Called before the task's `Reply` event is sent, so
/// the app knows a hand-off is coming when it sees the reply.
pub type HandOffSink = Arc<dyn Fn(HandOff) + Send + Sync>;

/// One finding, with an optional link.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Finding {
    pub text: String,
    #[serde(default)]
    pub url: Option<String>,
}

/// What a background task hands over.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HandOff {
    /// One or two sentences, said aloud.
    pub summary: String,
    pub title: String,
    /// The page to open on the user's screen.
    pub url: Option<String>,
    /// A file the task downloaded or made, checked to exist inside his own
    /// folders ([`result::checked_file`]): "show me" shows it in its folder.
    pub file: Option<std::path::PathBuf>,
    pub findings: Vec<Finding>,
    /// The back desk at the end (JPEG).
    pub screenshot: Option<Vec<u8>>,
}

#[derive(Debug, Deserialize)]
struct Args {
    summary: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    findings: Vec<Finding>,
}

/// Only web links are handed to the user's browser.
fn web(url: Option<String>) -> Option<String> {
    url.map(|u| u.trim().to_string())
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
}

/// Parse the model's arguments (pure, for tests). A `file` is kept only when
/// it is a real file inside `home` or his other folders ([`result::checked_file`]).
pub fn parse_in(args: serde_json::Value, home: Option<&std::path::Path>) -> Result<HandOff> {
    let file = args["file"].as_str().map(str::to_string);
    let mut h = parse(args)?;
    let his = HisFolders::new(home, &[]);
    h.file = file.and_then(|f| result::checked_file(&f, &his));
    Ok(h)
}

/// Parse the model's arguments without its file (pure, for tests).
pub fn parse(args: serde_json::Value) -> Result<HandOff> {
    let a: Args =
        serde_json::from_value(args).map_err(|e| CoreError::tool("hand_off", e.to_string()))?;
    if a.summary.trim().is_empty() {
        return Err(CoreError::tool("hand_off", "summary is empty"));
    }
    let findings = a
        .findings
        .into_iter()
        .filter(|f| !f.text.trim().is_empty())
        .map(|f| Finding {
            text: f.text,
            url: web(f.url),
        })
        .collect();
    Ok(HandOff {
        title: a
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| a.summary.chars().take(60).collect()),
        summary: a.summary,
        url: web(a.url),
        file: None,
        findings,
        screenshot: None,
    })
}

/// The tool. Registered only for background agents.
pub struct HandOffTool {
    /// The back desk the task ran on: its browser's page and a last screenshot.
    pub desk: Arc<dyn BackDesk>,
    pub sink: HandOffSink,
}

#[async_trait]
impl Tool for HandOffTool {
    fn name(&self) -> &'static str {
        "hand_off"
    }
    fn usage(&self) -> &'static str {
        r#"finish a background task and give the result to the user. args: {"summary":"one short sentence to say aloud","url":"https://best-page-to-show","file":"~/Downloads/the-file-you-downloaded-or-saved","title":"short title","findings":[{"text":"…","url":"https://…"}]}"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let home = cc_core::home::home_dir();
        let mut h = parse_in(args, home.as_deref())?;
        if h.url.is_none() {
            h.url = self.desk.current_url().await;
        }
        h.screenshot = self.desk.screenshot().await.ok().map(|s| s.jpeg);
        let summary = h.summary.clone();
        (self.sink)(h);
        Ok(ToolOutput {
            message: summary,
            files: vec![],
            finish: true,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_and_keeps_only_web_links() {
        let h = parse(json!({
            "summary": "The top story is about the new kernel.",
            "url": " https://lwn.net/a ",
            "findings": [
                {"text": "Kernel 7.1 is out", "url": "https://kernel.org"},
                {"text": "Sneaky", "url": "javascript:alert(1)"},
                {"text": "  "}
            ]
        }))
        .unwrap();
        assert_eq!(h.url.as_deref(), Some("https://lwn.net/a"));
        assert_eq!(h.findings.len(), 2);
        assert_eq!(h.findings[1].url, None);
        assert!(h.title.starts_with("The top story"));
    }

    #[test]
    fn a_file_is_kept_only_when_it_is_his_and_exists() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir(home.path().join("Downloads")).unwrap();
        std::fs::write(home.path().join("Downloads/f.iso"), b"x").unwrap();
        let h = parse_in(
            json!({"summary": "Done.", "file": "~/Downloads/f.iso"}),
            Some(home.path()),
        )
        .unwrap();
        assert!(
            h.file
                .as_ref()
                .is_some_and(|f| f.ends_with("Downloads/f.iso"))
        );
        for file in ["/etc/passwd", "~/Downloads/none.iso", "~/Downloads"] {
            let h = parse_in(json!({"summary": "Done.", "file": file}), Some(home.path())).unwrap();
            assert_eq!(h.file, None, "{file}");
        }
    }

    #[test]
    fn needs_a_summary() {
        assert!(parse(json!({"summary": " "})).is_err());
        assert!(parse(json!({"url": "https://x"})).is_err());
        let h = parse(json!({"summary": "s", "title": "Flights", "url": "file:///etc"})).unwrap();
        assert_eq!(h.title, "Flights");
        assert_eq!(h.url, None);
    }
}
