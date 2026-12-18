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

/// `output_dir` from the config, or [`default_output_dir`] when empty.
pub fn output_dir(configured: &str) -> PathBuf {
    if configured.is_empty() {
        default_output_dir()
    } else {
        cc_core::config::expand_home(configured)
    }
}

/// All tools. `output_dir` empty means [`default_output_dir`].
pub fn default_tools(output_dir: &str) -> Vec<Arc<dyn Tool>> {
    let dir = self::output_dir(output_dir);
    vec![
        Arc::new(crate::calculator::Calculator),
        Arc::new(crate::chart::ChartTool { dir: dir.clone() }),
        Arc::new(crate::diagram::DiagramTool { dir: dir.clone() }),
        Arc::new(crate::apps::OpenApp::default()),
        Arc::new(crate::apps::Open::default()),
        Arc::new(crate::files::FindFiles::new()),
        Arc::new(crate::drafts::DraftEmail { dir }),
    ]
}

/// Tools for a background task on the back desk: apps open there, nothing opens
/// on the user's screen (no email drafts), and `hand_off` ends the task.
pub fn background_tools(
    output_dir: &str,
    desk: cc_desktop::backdesk::BackDesktop,
    sink: crate::handoff::HandOffSink,
    hidden: Option<Arc<cc_core::privacy::Policy>>,
) -> Vec<Arc<dyn Tool>> {
    let dir = self::output_dir(output_dir);
    let target = crate::apps::Target::Back(desk.desk().clone());
    vec![
        Arc::new(crate::calculator::Calculator),
        Arc::new(crate::chart::ChartTool { dir: dir.clone() }),
        Arc::new(crate::diagram::DiagramTool { dir }),
        Arc::new(crate::apps::OpenApp {
            target: target.clone(),
            hidden,
        }),
        Arc::new(crate::apps::Open { target }),
        Arc::new(crate::files::FindFiles::new()),
        Arc::new(crate::handoff::HandOffTool { desk, sink }),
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
