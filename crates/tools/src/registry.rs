//! The default tool set.

use cc_core::traits::{AppLauncher, BackDesk, FileIndex, Tool};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Where tools save files when the config does not say: `~/Pictures/<app>`.
pub fn default_output_dir() -> PathBuf {
    default_output_dir_in(cc_core::home::home_dir().as_deref())
}

/// [`default_output_dir`] for a given home folder: `<home>/Pictures/<app>`, or
/// `<temp>/Pictures/<app>` when there is no home folder. `<app>` is
/// [`cc_core::app::name`].
pub fn default_output_dir_in(home: Option<&Path>) -> PathBuf {
    home.map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir)
        .join("Pictures")
        .join(cc_core::app::name())
}

/// `output_dir` from the config, or [`default_output_dir`] when empty.
pub fn output_dir(configured: &str) -> PathBuf {
    if configured.is_empty() {
        default_output_dir()
    } else {
        cc_core::config::expand_home(configured)
    }
}

/// What the tools need from the platform, as trait objects: `cc-tools` itself
/// has no platform dependency. `crates/app` builds it from `cc-desktop`.
#[derive(Clone)]
pub struct Platform {
    /// Finds, raises and launches the user's apps and opens files and links.
    pub launcher: Arc<dyn AppLauncher>,
    /// The desktop's full-text file index, if it has one (`find_files` then
    /// also matches words inside files).
    pub index: Option<Arc<dyn FileIndex>>,
}

fn find_files(platform: &Platform) -> crate::files::FindFiles {
    crate::files::FindFiles {
        index: platform.index.clone(),
        ..crate::files::FindFiles::new()
    }
}

/// All tools. `output_dir` empty means [`default_output_dir`].
pub fn default_tools(output_dir: &str, platform: &Platform) -> Vec<Arc<dyn Tool>> {
    let dir = self::output_dir(output_dir);
    let launcher = platform.launcher.clone();
    vec![
        Arc::new(crate::calculator::Calculator),
        Arc::new(crate::chart::ChartTool { dir: dir.clone() }),
        Arc::new(crate::diagram::DiagramTool { dir: dir.clone() }),
        Arc::new(crate::apps::OpenApp {
            launcher: launcher.clone(),
            target: crate::apps::Target::Main,
            hidden: None,
        }),
        Arc::new(crate::apps::Open {
            launcher: launcher.clone(),
            target: crate::apps::Target::Main,
        }),
        Arc::new(find_files(platform)),
        Arc::new(crate::drafts::DraftEmail { dir, launcher }),
    ]
}

/// Tools for a background task on the back desk: apps open there, nothing opens
/// on the user's screen (no email drafts), and `hand_off` ends the task. Apps in
/// `hidden` are never opened there.
pub fn background_tools(
    output_dir: &str,
    platform: &Platform,
    desk: Arc<dyn BackDesk>,
    sink: crate::handoff::HandOffSink,
    hidden: Option<Arc<cc_core::privacy::Policy>>,
) -> Vec<Arc<dyn Tool>> {
    let dir = self::output_dir(output_dir);
    let target = crate::apps::Target::Back(desk.clone());
    vec![
        Arc::new(crate::calculator::Calculator),
        Arc::new(crate::chart::ChartTool { dir: dir.clone() }),
        Arc::new(crate::diagram::DiagramTool { dir }),
        Arc::new(crate::apps::OpenApp {
            launcher: platform.launcher.clone(),
            target: target.clone(),
            hidden,
        }),
        Arc::new(crate::apps::Open {
            launcher: platform.launcher.clone(),
            target,
        }),
        Arc::new(find_files(platform)),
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
    use super::*;

    #[test]
    fn output_goes_to_pictures_named_after_the_app() {
        let home = Path::new("/home/u");
        assert_eq!(
            default_output_dir_in(Some(home)),
            home.join("Pictures").join("cclinux")
        );
    }

    #[test]
    fn without_a_home_folder_output_goes_to_temp() {
        assert_eq!(
            default_output_dir_in(None),
            std::env::temp_dir().join("Pictures").join("cclinux")
        );
    }

    #[test]
    fn the_default_uses_the_real_home_folder() {
        let home = cc_core::home::home_dir();
        assert_eq!(default_output_dir(), default_output_dir_in(home.as_deref()));
    }

    #[test]
    fn configured_output_dirs_expand_home() {
        let home = cc_core::home::home_dir().unwrap();
        assert_eq!(output_dir("~/Out"), home.join("Out"));
        assert_eq!(output_dir(""), default_output_dir());
    }

    #[test]
    fn stems() {
        let s = super::file_stem("Q3 Sales / 2026!");
        assert!(s.starts_with("q3-sales-2026-"), "{s}");
    }
}
