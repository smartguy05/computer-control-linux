//! GNOME's list of recently used files (`~/.local/share/recently-used.xbel`).
//!
//! Only files that still exist inside the home folder count, and never ones in
//! hidden folders.

use super::search::excluded;
use cc_core::memory::{Recents, Used, UsedKind};
use cc_core::uri::percent_decode;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// However often an app touched a file, it counts as at most this many uses.
const MAX_COUNT: f64 = 5.0;

/// Parse the list. `keep` decides which files count.
pub fn parse(xml: &str, home: &Path, keep: impl Fn(&Path) -> bool) -> Vec<Used> {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        tracing::warn!("recently-used.xbel could not be read");
        return Vec::new();
    };
    doc.descendants()
        .filter(|n| n.tag_name().name() == "bookmark")
        .filter_map(|b| {
            let href = b.attribute("href")?.strip_prefix("file://")?;
            let path = PathBuf::from(percent_decode(href));
            if !path.starts_with(home) || excluded(&path, home) || !keep(&path) {
                return None;
            }
            let last = b.attribute("modified")?.parse::<jiff::Timestamp>().ok()?;
            let count: f64 = b
                .descendants()
                .filter(|n| n.tag_name().name() == "application")
                .filter_map(|n| n.attribute("count")?.parse::<f64>().ok())
                .sum();
            Some(Used {
                kind: UsedKind::File,
                name: cc_core::config::collapse_home(&path, home),
                score: count.clamp(1.0, MAX_COUNT),
                last: last.as_second(),
            })
        })
        .collect()
}

/// Reads the list again only when it changed.
pub fn reader() -> Recents {
    let home = cc_core::home::home_dir().unwrap_or_default();
    let path = home.join(".local/share/recently-used.xbel");
    let cache: Mutex<(Option<SystemTime>, Vec<Used>)> = Mutex::default();
    Box::new(move || {
        let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut cache = cache.lock().unwrap();
        if cache.0 != changed {
            let xml = std::fs::read_to_string(&path).unwrap_or_default();
            let used = if xml.is_empty() {
                Vec::new()
            } else {
                parse(&xml, &home, Path::is_file)
            };
            *cache = (changed, used);
        }
        cache.1.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_local_files_in_home() {
        let mark = |href: &str, count: u32| {
            format!(
                r#"<bookmark href="{href}" added="2026-12-01T10:00:00Z" modified="2026-12-02T10:00:00.5Z" visited="2026-12-01T10:00:00Z">
                <info><metadata owner="http://freedesktop.org"><bookmark:applications>
                <bookmark:application name="x" exec="x" modified="2026-12-01T10:00:00Z" count="{count}"/>
                </bookmark:applications></metadata></info></bookmark>"#
            )
        };
        let xml = format!(
            r#"<?xml version="1.0"?><xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">{}{}{}{}{}</xbel>"#,
            mark("file:///home/u/My%20Docs/budget.xlsx", 2),
            mark("file:///home/u/.ssh/config", 2),
            mark("file:///etc/hosts", 2),
            mark("smb://nas/homes/x.txt", 2),
            mark("file:///home/u/gone.txt", 90),
        );
        let home = Path::new("/home/u");
        let used = parse(&xml, home, |p| !p.ends_with("gone.txt"));
        assert_eq!(used.len(), 1, "{used:?}");
        // `~` and the platform's separator (the list itself is GNOME's).
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(used[0].name, format!("~{sep}My Docs/budget.xlsx"));
        assert_eq!(used[0].score, 2.0);
        assert_eq!(parse(&xml, home, |_| true)[1].score, MAX_COUNT);
        assert!(parse("<broken", home, |_| true).is_empty());
    }
}
