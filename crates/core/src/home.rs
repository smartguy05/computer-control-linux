//! The user's home folder, and paths written with `~`.
//!
//! Nothing reads `$HOME` directly: it is unset on Windows (which has a profile
//! folder instead). [`home_dir`] asks the `directories` crate, which reads `$HOME`
//! on Linux, so Linux behaviour is unchanged. The `_in` functions take the home
//! folder as an argument: that is the seam tests use, since they must not depend on
//! (or change) the real one.
//!
//! `cc_core::config::{expand_home, collapse_home}` are these functions.

mod his;
mod place;

pub use his::HisFolders;
pub use place::{drive, is_local, is_named_in, is_same_name, is_within, real};

use std::path::{Path, PathBuf};

/// The user's home folder, if the system has one.
pub fn home_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
}

/// The user's downloads folder (its own name on his system), if it has one.
pub fn downloads_dir() -> Option<PathBuf> {
    directories::UserDirs::new().and_then(|u| u.download_dir().map(Path::to_path_buf))
}

/// The prefixes that mean "in the home folder". A backslash is an ordinary file
/// name character on unix, so `~\` only counts on Windows.
const PREFIXES: &[&str] = if cfg!(windows) {
    &["~/", "~\\"]
} else {
    &["~/"]
};

/// Expand a leading `~/` (and on Windows also `~\`) using [`home_dir`].
pub fn expand_home(path: &str) -> PathBuf {
    expand_home_in(path, home_dir().as_deref())
}

/// Expand a leading `~/` (and on Windows also `~\`) to `home`. Anything else, or
/// any path when there is no home folder, is returned as it is.
pub fn expand_home_in(path: &str, home: Option<&Path>) -> PathBuf {
    let rest = PREFIXES.iter().find_map(|p| path.strip_prefix(p));
    match (rest, home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

/// `path` with the home folder written as `~` (and the platform's separator after
/// it); a path outside `home` is returned in full.
pub fn collapse_home(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\Users\u")
        } else {
            PathBuf::from("/home/u")
        }
    }

    #[test]
    fn tilde_slash_expands() {
        let h = home();
        assert_eq!(
            expand_home_in("~/models/a.bin", Some(&h)),
            h.join("models/a.bin")
        );
    }

    #[test]
    fn other_paths_are_left_alone() {
        let h = home();
        for p in ["/etc/x", "relative/x", "~user/x", "~", "a/~/b", ""] {
            assert_eq!(expand_home_in(p, Some(&h)), PathBuf::from(p), "{p:?}");
        }
    }

    #[test]
    fn without_a_home_folder_nothing_expands() {
        assert_eq!(expand_home_in("~/x", None), PathBuf::from("~/x"));
    }

    #[cfg(windows)]
    #[test]
    fn tilde_backslash_expands_on_windows() {
        let h = home();
        assert_eq!(
            expand_home_in(r"~\Documents\a.txt", Some(&h)),
            h.join(r"Documents\a.txt")
        );
    }

    #[cfg(unix)]
    #[test]
    fn tilde_backslash_is_an_ordinary_name_on_unix() {
        // A backslash is a legal file name character here: behaviour stays as it was.
        let h = home();
        assert_eq!(expand_home_in(r"~\x", Some(&h)), PathBuf::from(r"~\x"));
    }

    #[cfg(unix)]
    #[test]
    fn collapse_writes_tilde_slash_on_unix() {
        let h = home();
        assert_eq!(
            collapse_home(&h.join("Documents/a.txt"), &h),
            "~/Documents/a.txt"
        );
        assert_eq!(collapse_home(Path::new("/etc/x"), &h), "/etc/x");
    }

    #[cfg(windows)]
    #[test]
    fn collapse_writes_tilde_backslash_on_windows() {
        let h = home();
        assert_eq!(
            collapse_home(&h.join(r"Documents\a.txt"), &h),
            r"~\Documents\a.txt"
        );
        assert_eq!(collapse_home(Path::new(r"D:\x"), &h), r"D:\x");
    }

    #[test]
    fn collapse_then_expand_round_trips() {
        let h = home();
        let p = h.join("Documents").join("a.txt");
        assert_eq!(expand_home_in(&collapse_home(&p, &h), Some(&h)), p);
    }

    #[test]
    fn the_real_home_folder_is_found() {
        let h = home_dir().expect("CI and dev machines have a home folder");
        assert!(h.is_absolute(), "{}", h.display());
        #[cfg(unix)]
        if let Some(env) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            assert_eq!(h, PathBuf::from(env), "Linux keeps using $HOME");
        }
    }

    #[test]
    fn expand_home_uses_the_real_home_folder() {
        let h = home_dir().unwrap();
        assert_eq!(expand_home("~/x"), h.join("x"));
        assert_eq!(expand_home("/abs"), PathBuf::from("/abs"));
    }
}
