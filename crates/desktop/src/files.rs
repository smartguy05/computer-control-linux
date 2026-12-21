//! [`FileIndex`] for GNOME: full-text lookups through `localsearch search`.

use async_trait::async_trait;
use cc_core::traits::FileIndex;
use std::path::PathBuf;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(8);

/// GNOME's file index. Answers nothing (not an error) when `localsearch` is
/// missing, slow or fails.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalSearch;

#[async_trait]
impl FileIndex for LocalSearch {
    async fn search(&self, words: &[String], limit: usize) -> Vec<PathBuf> {
        if words.is_empty() {
            return Vec::new();
        }
        let mut cmd = tokio::process::Command::new("localsearch");
        cmd.arg("search")
            .arg("--files")
            .arg("--limit")
            .arg(limit.to_string())
            .args(words)
            .env("NO_COLOR", "1")
            .kill_on_drop(true);
        match tokio::time::timeout(TIMEOUT, cmd.output()).await {
            Ok(Ok(out)) if out.status.success() => {
                cc_core::uri::file_uri_lines(&String::from_utf8_lossy(&out.stdout))
            }
            Ok(Ok(out)) => {
                tracing::debug!("localsearch failed: {}", out.status);
                Vec::new()
            }
            Ok(Err(e)) => {
                tracing::debug!("localsearch unavailable: {e}");
                Vec::new()
            }
            Err(_) => {
                tracing::debug!("localsearch timed out");
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn no_words_ask_nothing() {
        assert!(LocalSearch.search(&[], 10).await.is_empty());
    }
}
