//! Paths in a command: whether one is outside the user's own folders, a whole
//! disk, and how it is said ("Downloads", never a path).

use super::split::SUBSTITUTED;
use crate::action::about::shorten;

/// Longest file or folder name said.
const NAME_CHARS: usize = 30;

/// Where the command's relative paths are, as far as its `cd`s say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::action) enum Cwd {
    /// The home folder or below it (a terminal starts there).
    #[default]
    Home,
    /// Somewhere else, or not known.
    Elsewhere,
}

/// The ways of writing the home folder at a path's start.
const HOME_SIGNS: &[&str] = &[
    "~",
    "$home",
    "${home}",
    "%userprofile%",
    "$env:userprofile",
    "$env:home",
];

/// Folders anyone may write to that hold nothing of his.
const SCRATCH: &[&str] = &[
    "/tmp",
    "/var/tmp",
    "/dev/null",
    "/dev/stdout",
    "/dev/stderr",
];

/// Whether writing to `path` changes something outside his own folders:
/// anywhere not under the home folder (`home`, `~` and its other spellings)
/// or a scratch folder, a path that climbs out with `..`, one made from a
/// variable or a substitution (not known), and, after a `cd` elsewhere,
/// every relative one.
pub(super) fn outside(path: &str, home: Option<&str>, cwd: Cwd) -> bool {
    let p = path.trim();
    if p.is_empty() {
        return false;
    }
    let lower = p.to_lowercase();
    if lower.split(['/', '\\']).any(|c| c == "..") {
        return true;
    }
    if HOME_SIGNS.iter().any(|h| {
        lower == *h || lower.starts_with(&format!("{h}/")) || lower.starts_with(&format!("{h}\\"))
    }) {
        return false;
    }
    if p.contains(SUBSTITUTED) || p.starts_with('$') || p.starts_with('%') {
        return true;
    }
    let unix_home = home.map(|h| h.trim_end_matches('/'));
    if p.starts_with('/') {
        let under = |root: &str| p == root || p.starts_with(&format!("{root}/"));
        return !(unix_home.is_some_and(|h| !h.is_empty() && under(h))
            || SCRATCH.iter().any(|s| under(s)));
    }
    if is_windows_absolute(p) {
        // C:\Users\<his name>\… is his.
        let name = unix_home
            .and_then(|h| h.rsplit(['/', '\\']).next())
            .map(str::to_lowercase);
        let users = lower.replace('/', "\\");
        return !name.is_some_and(|n| {
            users
                .get(1..)
                .is_some_and(|rest| rest.starts_with(&format!(":\\users\\{n}")))
        });
    }
    cwd == Cwd::Elsewhere
}

fn is_windows_absolute(p: &str) -> bool {
    let b = p.as_bytes();
    p.starts_with("\\\\") || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

/// Whether `path` is a whole disk or partition (`/dev/sdb`, `\\.\PhysicalDrive1`).
pub(super) fn is_disk(path: &str) -> bool {
    let p = path.trim().to_lowercase();
    (p.starts_with("/dev/")
        && !SCRATCH.contains(&p.as_str())
        && p != "/dev/zero"
        && p != "/dev/random"
        && p != "/dev/urandom")
        || p.contains("physicaldrive")
}

/// Where `cd path` goes.
pub(super) fn cd(path: Option<&str>, home: Option<&str>, cwd: Cwd) -> Cwd {
    match path {
        None | Some("~") => Cwd::Home,
        Some("-") => Cwd::Elsewhere,
        Some(p) if outside(p, home, cwd) => Cwd::Elsewhere,
        Some(_) => cwd,
    }
}

/// A path as said: its last part ("Downloads" of `~/Downloads/`), "your home
/// folder" for the home folder, "this folder" for `.`, "all the files here"
/// for `*`; a name made from a substitution or variable is "a file".
pub(super) fn name(path: &str, home: Option<&str>) -> String {
    let p = path.trim().trim_end_matches(['/', '\\']);
    let lower = p.to_lowercase();
    if p.is_empty() {
        return "the top folder".into();
    }
    if HOME_SIGNS.contains(&lower.as_str()) || home.is_some_and(|h| h.trim_end_matches('/') == p) {
        return "your home folder".into();
    }
    if p == "." {
        return "this folder".into();
    }
    let last = p.rsplit(['/', '\\']).next().unwrap_or(p);
    if last == "*" || last == "*.*" {
        return "all the files here".into();
    }
    if last.contains(SUBSTITUTED) || last.contains('$') || last.contains('%') || last.is_empty() {
        return "a file".into();
    }
    shorten(last, NAME_CHARS)
}

/// "a", "a and b", "a, b and 3 more".
pub(super) fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

/// The folder `path` is in, as "into your Downloads folder" / "into your home
/// folder"; `None` for a bare name (the current folder is not known).
pub(super) fn into_folder(path: &str, home: Option<&str>) -> Option<String> {
    let p = path.trim();
    let (dir, _) = p.rsplit_once(['/', '\\'])?;
    let named = name(dir, home);
    Some(match named.as_str() {
        "your home folder" => "into your home folder".into(),
        "a file" | "the top folder" => return None,
        n => {
            let at_home = HOME_SIGNS.iter().any(|h| dir.to_lowercase().starts_with(h))
                || home.is_some_and(|h| dir.starts_with(h.trim_end_matches('/')));
            if at_home {
                format!("into your {n} folder")
            } else {
                format!("into the {n} folder")
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Option<&str> = Some("/home/ann");

    #[test]
    fn outside_his_folders() {
        for p in [
            "/etc/hosts",
            "/usr/local/bin",
            "../x",
            "~/../bob",
            "$DIR/x",
            "C:\\Windows",
            "/",
        ] {
            assert!(outside(p, HOME, Cwd::Home), "{p}");
        }
        for p in [
            "notes.txt",
            "~/x",
            "/home/ann/x",
            "/tmp/a",
            "$HOME/x",
            "C:\\Users\\Ann\\x",
            "*",
        ] {
            assert!(!outside(p, HOME, Cwd::Home), "{p}");
        }
        assert!(outside("notes.txt", HOME, Cwd::Elsewhere));
        assert!(
            outside("/home/annie/x", HOME, Cwd::Home),
            "a prefix is not a folder"
        );
    }

    #[test]
    fn names_as_said() {
        assert_eq!(name("~/Downloads/", HOME), "Downloads");
        assert_eq!(name("~", HOME), "your home folder");
        assert_eq!(name("/home/ann", HOME), "your home folder");
        assert_eq!(name("*", HOME), "all the files here");
        assert_eq!(
            listed(&["a".into(), "b".into(), "c".into(), "d".into()]),
            "a, b and 2 more"
        );
        assert_eq!(
            into_folder("~/Downloads/x.iso", HOME).as_deref(),
            Some("into your Downloads folder")
        );
        assert_eq!(into_folder("x.iso", HOME), None);
    }
}
