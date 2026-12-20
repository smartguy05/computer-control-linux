//! `find_files`: find files in the user's home folder by name, kind, age or contents.
//!
//! Read-only. Names are matched by walking the folder (hidden and build folders skipped);
//! words inside files come from GNOME's index (`localsearch`) when it is available.

pub mod index;
pub mod recents;
pub mod search;

use async_trait::async_trait;
use cc_core::traits::{FileIndex, Tool, ToolOutput};
use cc_core::{CoreError, Result};
use search::{Hit, Query};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// Most results returned to the model.
const MAX_RESULTS: usize = 20;

pub struct FindFiles {
    /// Searches never leave this folder.
    pub home: PathBuf,
    /// The desktop's full-text index for words inside files (`None`: names only).
    pub index: Option<Arc<dyn FileIndex>>,
}

impl FindFiles {
    /// Searches the user's home folder, by name only. Set [`FindFiles::index`]
    /// to also match words inside files.
    pub fn new() -> Self {
        let home = cc_core::home::home_dir().unwrap_or_default();
        Self { home, index: None }
    }

    /// The folder to search: `folder` if given (must be inside home), else home.
    fn root(&self, folder: Option<&str>) -> Result<PathBuf> {
        let home = self
            .home
            .canonicalize()
            .map_err(|_| CoreError::tool("find_files", "home folder not found"))?;
        let Some(folder) = folder.filter(|f| !f.trim().is_empty()) else {
            return Ok(home);
        };
        let path = match folder.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None if folder == "~" => home.clone(),
            None => PathBuf::from(folder),
        };
        let path = path.canonicalize().map_err(|_| {
            CoreError::tool("find_files", format!("folder `{folder}` does not exist"))
        })?;
        if !path.starts_with(&home) {
            return Err(CoreError::tool(
                "find_files",
                "only folders inside the home folder can be searched",
            ));
        }
        Ok(path)
    }
}

impl Default for FindFiles {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for FindFiles {
    fn name(&self) -> &'static str {
        "find_files"
    }
    fn usage(&self) -> &'static str {
        r#"find files in the user's home folder (read-only, newest first). Use it before opening, editing or attaching a file whose location you don't know. args: {"query":"budget 2026", "kind":"spreadsheet|document|pdf|presentation|image|video|audio|text|<extension>" (optional), "days":30 (changed within, optional), "folder":"~/Documents" (optional), "contents":true (also match words inside files, optional)}"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let text = args["query"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();
        let kind = args["kind"].as_str().filter(|k| !k.trim().is_empty());
        if text.is_empty() && kind.is_none() {
            return Err(CoreError::tool("find_files", "missing query"));
        }
        if let Some(k) = kind
            && search::extensions(k).is_empty()
        {
            return Err(CoreError::tool("find_files", format!("unknown kind `{k}`")));
        }
        let query = Query::new(&text, kind, args["days"].as_u64());
        let root = self.root(args["folder"].as_str())?;
        let now = SystemTime::now();

        let mut hits = {
            let (root, query) = (root.clone(), query.clone());
            tokio::task::spawn_blocking(move || search::walk(&root, &query, now))
                .await
                .unwrap_or_default()
        };
        let contents = args["contents"].as_bool().unwrap_or(false);
        if let Some(index) = &self.index
            && (contents || hits.is_empty())
        {
            let _ = index;
            todo!("C3: ask the FileIndex instead of localsearch");
            for path in index::search(&query.words, 100).await {
                if path.starts_with(&root)
                    && !search::excluded(&path, &root)
                    && query.kind_matches(&path.to_string_lossy())
                    && let Some(hit) = search::hit(path)
                    && query.recent_enough(hit.modified, now)
                {
                    hits.push(hit);
                }
            }
        }
        Ok(ToolOutput {
            message: report(rank(hits), &text, &root, now),
            ..Default::default()
        })
    }
}

/// Newest first, without duplicates, at most [`MAX_RESULTS`].
fn rank(mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
    hits.dedup_by(|a, b| a.path == b.path);
    hits.truncate(MAX_RESULTS);
    hits
}

fn report(hits: Vec<Hit>, text: &str, root: &Path, now: SystemTime) -> String {
    if hits.is_empty() {
        return format!(
            "No files matching `{text}` in {}. Try fewer or different words, another kind, or contents:true.",
            root.display()
        );
    }
    let mut out = format!("{} file(s), newest first:\n", hits.len());
    for h in &hits {
        out.push_str(&format!(
            "{} ({}, {})\n",
            h.path.display(),
            ago(h.modified, now),
            size(h.size)
        ));
    }
    out
}

fn ago(t: SystemTime, now: SystemTime) -> String {
    let secs = now.duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..3_600 => "changed within the hour".into(),
        3_600..86_400 => format!("changed {} h ago", secs / 3_600),
        _ => format!("changed {} days ago", secs / 86_400),
    }
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1_024 => format!("{bytes} B"),
        1_024..1_048_576 => format!("{} KB", bytes / 1_024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn searches_the_users_home_folder_by_default() {
        let found = FindFiles::new();
        assert_eq!(Some(found.home), cc_core::home::home_dir());
    }

    fn home() -> (tempfile::TempDir, FindFiles) {
        let dir = tempfile::tempdir().unwrap();
        for f in [
            "Documents/Budget 2026.xlsx",
            "Documents/trip.md",
            ".ssh/budget",
        ] {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "hello").unwrap();
        }
        let tool = FindFiles {
            home: dir.path().into(),
            index: None,
        };
        (dir, tool)
    }

    #[tokio::test]
    async fn lists_matches_with_full_paths() {
        let (dir, tool) = home();
        let out = tool.run(json!({"query":"budget"})).await.unwrap().message;
        let root = dir.path().canonicalize().unwrap();
        assert!(out.starts_with("1 file(s)"), "{out}");
        assert!(out.contains(&format!("{}/Documents/Budget 2026.xlsx", root.display())));
        assert!(!out.contains(".ssh"));
    }

    #[tokio::test]
    async fn kind_alone_is_a_query_and_misses_say_so() {
        let (_dir, tool) = home();
        let out = tool.run(json!({"kind":"text"})).await.unwrap().message;
        assert!(out.contains("trip.md"), "{out}");
        let none = tool.run(json!({"query":"zebra"})).await.unwrap().message;
        assert!(none.starts_with("No files matching `zebra`"), "{none}");
    }

    #[tokio::test]
    async fn rejects_bad_args_and_folders_outside_home() {
        let (_dir, tool) = home();
        assert!(tool.run(json!({})).await.is_err());
        assert!(tool.run(json!({"query":"a","kind":"bogus"})).await.is_err());
        assert!(
            tool.run(json!({"query":"a","folder":"/etc"}))
                .await
                .is_err()
        );
        assert!(
            tool.run(json!({"query":"a","folder":"~/../"}))
                .await
                .is_err()
        );
        let ok = tool
            .run(json!({"query":"trip","folder":"~/Documents"}))
            .await;
        assert!(ok.unwrap().message.contains("trip.md"));
    }

    #[test]
    fn ranks_newest_first_and_dedupes() {
        let now = SystemTime::now();
        let h = |p: &str, age: u64| Hit {
            path: p.into(),
            modified: now - Duration::from_secs(age),
            size: 1,
        };
        let ranked = rank(vec![h("/a", 50), h("/b", 10), h("/a", 50)]);
        let paths: Vec<_> = ranked.iter().map(|h| h.path.clone()).collect();
        assert_eq!(paths, [PathBuf::from("/b"), PathBuf::from("/a")]);
    }

    #[test]
    fn human_ages_and_sizes() {
        let now = SystemTime::now();
        assert_eq!(
            ago(now - Duration::from_secs(3 * 86_400), now),
            "changed 3 days ago"
        );
        assert_eq!(size(2_048), "2 KB");
        assert_eq!(size(3 * 1_048_576), "3.0 MB");
    }
}
