//! The default tool set.

use cc_core::traits::Tool;
use std::path::PathBuf;
use std::sync::Arc;

/// Where tools save files when the config does not say: `~/Pictures/cclinux`.
pub fn default_output_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    home.join("Pictures").join("cclinux")
}

/// All tools. `output_dir` empty means [`default_output_dir`].
pub fn default_tools(output_dir: &str) -> Vec<Arc<dyn Tool>> {
    let dir = if output_dir.is_empty() {
        default_output_dir()
    } else {
        cc_core::config::expand_home(output_dir)
    };
    vec![
        Arc::new(crate::calculator::Calculator),
        Arc::new(crate::chart::ChartTool { dir: dir.clone() }),
        Arc::new(crate::diagram::DiagramTool { dir: dir.clone() }),
        Arc::new(crate::apps::OpenApp),
        Arc::new(crate::apps::Open),
        Arc::new(crate::files::FindFiles::new()),
        Arc::new(crate::drafts::DraftEmail { dir }),
    ]
}

/// A filesystem-safe file stem from a title, with a timestamp to avoid clobbering.
pub fn file_stem(title: &str) -> String {
    let slug: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let slug = if slug.is_empty() {
        "output".to_string()
    } else {
        slug.chars().take(40).collect()
    };
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{slug}-{secs}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn stems() {
        let s = super::file_stem("Q3 Sales / 2026!");
        assert!(s.starts_with("q3-sales-2026-"), "{s}");
    }
}
