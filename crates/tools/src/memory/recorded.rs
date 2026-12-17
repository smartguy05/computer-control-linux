//! Counts what the user has the assistant open and use.

use async_trait::async_trait;
use cc_core::Result;
use cc_core::config::{collapse_home, expand_home};
use cc_core::memory::{Memory, UsedKind};
use cc_core::traits::{Tool, ToolOutput};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A tool whose successful calls are counted.
pub struct Recorded {
    pub tool: Arc<dyn Tool>,
    pub memory: Arc<Memory>,
}

/// The host of a web address, without "www.".
fn host(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    // Never keep a user name or password from the address.
    let host = authority.rsplit('@').next()?;
    let host = host.split(':').next()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    (!host.is_empty()).then_some(host)
}

/// What one call used.
pub fn uses(tool: &str, args: &Value, home: &Path) -> Vec<(UsedKind, String)> {
    let mut out = Vec::new();
    match tool {
        "open" => {
            let target = args["target"].as_str().unwrap_or_default();
            if let Some(host) = host(target) {
                out.push((UsedKind::Site, host.to_string()));
            } else if !target.is_empty() {
                let path = match target.strip_prefix("~/") {
                    Some(rest) => home.join(rest),
                    None => expand_home(target),
                };
                out.push((UsedKind::File, collapse_home(&path, home)));
            }
        }
        "open_app" => {
            if let Some(name) = args["name"].as_str() {
                out.push((UsedKind::App, name.to_string()));
            }
        }
        // How the user is served, not what they use.
        "recall" | "schedule" | "find_files" => {}
        _ => {
            out.push((UsedKind::Tool, tool.to_string()));
            if tool == "chart"
                && let Some(kind) = args["kind"].as_str()
            {
                out.push((UsedKind::Chart, kind.to_string()));
            }
        }
    }
    out
}

#[async_trait]
impl Tool for Recorded {
    fn name(&self) -> &'static str {
        self.tool.name()
    }
    fn usage(&self) -> &'static str {
        self.tool.usage()
    }
    async fn run(&self, args: Value) -> Result<ToolOutput> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let used = uses(self.name(), &args, &home);
        let out = self.tool.run(args).await?;
        let memory = self.memory.clone();
        let _ = tokio::task::spawn_blocking(move || {
            for (kind, name) in used {
                memory.record(kind, &name);
            }
        })
        .await;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::testing::EchoTool;
    use serde_json::json;

    #[test]
    fn knows_what_was_used() {
        let home = Path::new("/home/u");
        let one = |tool: &str, args: Value| uses(tool, &args, home);
        assert_eq!(
            one(
                "open",
                json!({"target": "https://me:pw@www.lwn.net:443/a?token=1"})
            ),
            [(UsedKind::Site, "lwn.net".to_string())]
        );
        assert_eq!(
            one("open", json!({"target": "/home/u/a.txt"})),
            one("open", json!({"target": "~/a.txt"}))
        );
        assert_eq!(
            one("open_app", json!({"name": "GIMP"})),
            [(UsedKind::App, "GIMP".to_string())]
        );
        assert_eq!(one("chart", json!({"kind": "bar"})).len(), 2);
        assert!(one("recall", json!({"query": "x"})).is_empty());
    }

    #[tokio::test]
    async fn counts_calls() {
        let dir = tempfile::tempdir().unwrap();
        let memory = Arc::new(Memory::open(dir.path(), &Default::default()));
        let tool = Recorded {
            tool: Arc::new(EchoTool),
            memory: memory.clone(),
        };
        assert_eq!(tool.name(), "echo");
        tool.run(json!({"text": "hi"})).await.unwrap();
        assert_eq!(memory.used()[0].name, "echo");
    }
}
