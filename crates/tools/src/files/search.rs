//! Finding files by name under a folder: what counts as a match and where not to look.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Folders that are never worth searching (build output, caches, package stores).
const SKIP: &[&str] = &[
    "node_modules",
    "target",
    "__pycache__",
    "venv",
    "site-packages",
    "snap",
    "Library",
    "obj",
    "bin",
    "dist",
    "build",
];
/// How deep the walk goes below the root.
const MAX_DEPTH: usize = 10;
/// Stop after this many directory entries, so a huge home folder cannot stall a turn.
const MAX_ENTRIES: usize = 300_000;

/// What the user is looking for.
#[derive(Debug, Clone, Default)]
pub struct Query {
    /// Lowercased words that must all appear in the file name.
    pub words: Vec<String>,
    /// Allowed extensions (lowercase, no dot); empty means any.
    pub extensions: Vec<&'static str>,
    /// Only files changed within this long.
    pub within: Option<Duration>,
}

/// A found file.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub modified: SystemTime,
    pub size: u64,
}

impl Query {
    pub fn new(text: &str, kind: Option<&str>, days: Option<u64>) -> Self {
        Self {
            words: text
                .split(|c: char| c.is_whitespace() || c == '_' || c == '-' || c == '.')
                .filter(|w| !w.is_empty())
                .map(str::to_lowercase)
                .collect(),
            extensions: kind.map(extensions).unwrap_or_default(),
            within: days.map(|d| Duration::from_secs(d * 86_400)),
        }
    }

    /// Whether a file name passes the word and kind filters.
    pub fn name_matches(&self, name: &str) -> bool {
        let lower = name.to_lowercase();
        self.words.iter().all(|w| lower.contains(w.as_str())) && self.kind_matches(&lower)
    }

    pub fn kind_matches(&self, name: &str) -> bool {
        if self.extensions.is_empty() {
            return true;
        }
        let ext = Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();
        self.extensions.contains(&ext.as_str())
    }

    pub fn recent_enough(&self, modified: SystemTime, now: SystemTime) -> bool {
        match self.within {
            Some(limit) => now.duration_since(modified).is_ok_and(|age| age <= limit),
            None => true,
        }
    }
}

/// Extensions for a spoken kind of file. Unknown kinds are treated as an extension ("md").
pub fn extensions(kind: &str) -> Vec<&'static str> {
    match kind.trim().trim_start_matches('.').to_lowercase().as_str() {
        "spreadsheet" | "sheet" | "excel" => vec!["xlsx", "xls", "ods", "csv"],
        "document" | "doc" | "word" => vec!["docx", "doc", "odt", "rtf", "txt", "md", "pdf"],
        "pdf" => vec!["pdf"],
        "presentation" | "slides" => vec!["pptx", "ppt", "odp"],
        "image" | "photo" | "picture" => vec!["png", "jpg", "jpeg", "gif", "webp", "heic", "svg"],
        "video" => vec!["mp4", "mkv", "webm", "mov", "avi"],
        "audio" | "music" => vec!["mp3", "flac", "ogg", "wav", "m4a", "opus"],
        "text" => vec!["txt", "md"],
        other => KNOWN.iter().copied().filter(|e| *e == other).collect(),
    }
}

/// Plain extensions accepted as a kind of their own.
const KNOWN: &[&str] = &[
    "txt", "md", "csv", "json", "toml", "yaml", "yml", "html", "xml", "pdf", "docx", "xlsx", "odt",
    "ods", "pptx", "zip", "png", "jpg", "svg", "mp3", "mp4", "eml", "log",
];

/// True for paths inside a hidden or skipped folder (relative to `root`).
pub fn excluded(path: &Path, root: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let mut parts = rel.components().peekable();
    while let Some(part) = parts.next() {
        let name = part.as_os_str().to_string_lossy();
        let is_dir = parts.peek().is_some();
        if name.starts_with('.') || (is_dir && SKIP.contains(&name.as_ref())) {
            return true;
        }
    }
    false
}

/// Walk `root` for files whose names match. Hidden and skipped folders are not entered.
pub fn walk(root: &Path, query: &Query, now: SystemTime) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut seen = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_ENTRIES {
                tracing::debug!("find_files: stopped after {MAX_ENTRIES} entries");
                return hits;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if depth < MAX_DEPTH && !SKIP.contains(&name.as_str()) {
                    stack.push((entry.path(), depth + 1));
                }
            } else if kind.is_file()
                && query.name_matches(&name)
                && let Some(hit) = hit(entry.path())
                && query.recent_enough(hit.modified, now)
            {
                hits.push(hit);
            }
        }
    }
    hits
}

/// Metadata for a path, if it is a readable regular file.
pub fn hit(path: PathBuf) -> Option<Hit> {
    let meta = std::fs::metadata(&path).ok()?;
    meta.is_file().then(|| Hit {
        modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        size: meta.len(),
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for f in [
            "Documents/Budget 2026.xlsx",
            "Documents/budget-notes.md",
            "Documents/old/budget_2019.ods",
            "Code/app/node_modules/budget/index.js",
            ".cache/budget.xlsx",
            "Pictures/cat.png",
        ] {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        dir
    }

    fn names(hits: &[Hit]) -> Vec<String> {
        let mut v: Vec<_> = hits
            .iter()
            .map(|h| h.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn finds_by_name_and_skips_hidden_and_build_folders() {
        let dir = tree();
        let hits = walk(
            dir.path(),
            &Query::new("budget", None, None),
            SystemTime::now(),
        );
        assert_eq!(
            names(&hits),
            ["Budget 2026.xlsx", "budget-notes.md", "budget_2019.ods"]
        );
    }

    #[test]
    fn every_word_must_match_in_any_order() {
        let dir = tree();
        let q = Query::new("2026 budget", None, None);
        assert_eq!(
            names(&walk(dir.path(), &q, SystemTime::now())),
            ["Budget 2026.xlsx"]
        );
    }

    #[test]
    fn kind_filters_extensions() {
        let dir = tree();
        let q = Query::new("budget", Some("spreadsheet"), None);
        assert_eq!(
            names(&walk(dir.path(), &q, SystemTime::now())),
            ["Budget 2026.xlsx", "budget_2019.ods"]
        );
        let md = Query::new("budget", Some("md"), None);
        assert_eq!(
            names(&walk(dir.path(), &md, SystemTime::now())),
            ["budget-notes.md"]
        );
        assert!(extensions("nonsense").is_empty());
    }

    #[test]
    fn days_limits_age() {
        let q = Query::new("x", None, Some(30));
        let now = SystemTime::now();
        assert!(q.recent_enough(now - Duration::from_secs(86_400), now));
        assert!(!q.recent_enough(now - Duration::from_secs(40 * 86_400), now));
        assert!(Query::new("x", None, None).recent_enough(SystemTime::UNIX_EPOCH, now));
    }

    #[test]
    fn excluded_paths() {
        let root = Path::new("/home/u");
        assert!(excluded(Path::new("/home/u/.ssh/id_rsa"), root));
        assert!(excluded(
            Path::new("/home/u/Code/x/node_modules/a.js"),
            root
        ));
        assert!(!excluded(Path::new("/home/u/Documents/target.txt"), root));
        assert!(!excluded(Path::new("/home/u/Documents/a.pdf"), root));
    }
}
