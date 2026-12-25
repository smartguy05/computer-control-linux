//! Whether two paths are the same place, or one in the other.
//!
//! One folder has several spellings: through a link (`/home` on another disk),
//! and on Windows also `c:\users\ann`, `C:/Users/ann` and `\\?\C:\Users\ann`
//! (what `Path::canonicalize` gives). `Path`'s own `==` and `starts_with` take
//! them for different places, so his folders are only ever compared here.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf, Prefix};

/// Whether `path` is `folder` or in it, however both are spelled and whether or
/// not anything is there yet. On Windows upper and lower case are the same.
pub fn is_within(path: &Path, folder: &Path) -> bool {
    is_named_in(&real(path), &real(folder))
}

/// [`is_within`] by the names alone, asking the system nothing: for paths
/// whose links were followed already ([`real`], or a watcher of such a folder).
pub fn is_named_in(path: &Path, folder: &Path) -> bool {
    match (parts(path), parts(folder)) {
        (Some(path), Some(folder)) => path.starts_with(&folder),
        _ => false,
    }
}

/// Whether both are the same name of one place, by the names alone.
pub fn is_same_name(a: &Path, b: &Path) -> bool {
    parts(a).is_some_and(|a| parts(b) == Some(a))
}

/// What follows `folder` in `path`, when it is named in it ([`is_named_in`]).
pub(super) fn parts_in<'a>(path: &'a Path, folder: &Path) -> Option<Vec<Component<'a>>> {
    let named = |p: &Path| p.components().filter(|c| *c != Component::CurDir).count();
    is_named_in(path, folder).then(|| {
        let all = path.components().filter(|c| *c != Component::CurDir);
        all.skip(named(folder)).collect()
    })
}

/// The letter of the drive `path` is on, a capital (Windows).
pub fn drive(path: &Path) -> Option<char> {
    match path.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some(d.to_ascii_uppercase() as char),
            _ => None,
        },
        _ => None,
    }
}

/// `path` with the links in the part of it that is there followed. A path to
/// another computer ([`is_local`]) is left as it is.
pub fn real(path: &Path) -> PathBuf {
    let there = |a: &Path| {
        let real = a.canonicalize().ok()?;
        let rest = path.strip_prefix(a).ok()?;
        Some(match rest.as_os_str().is_empty() {
            true => real,
            false => real.join(rest),
        })
    };
    let known = is_local(path).then(|| path.ancestors().find_map(there));
    known.flatten().unwrap_or_else(|| path.to_path_buf())
}

/// Whether looking at `path` stays on this computer. On Windows a path to
/// another computer (`\\server\share`) or a device (`\\.\…`) does not: to look
/// whether it is there already sends that server his sign-in, so a path that a
/// model or a page wrote is checked with this BEFORE anything asks the system
/// about it. Elsewhere every path stays here.
pub fn is_local(path: &Path) -> bool {
    let mut parts = path.components();
    match parts.next() {
        Some(Component::Prefix(p)) => {
            matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }
        // `\??\UNC\…`, the system's own spelling of any of them.
        Some(Component::RootDir) if cfg!(windows) => {
            parts.next() != Some(Component::Normal(OsStr::new("??")))
        }
        _ => true,
    }
}

/// The names `path` is made of, alike for each spelling of them. `None` for
/// one that does not say where it is, or goes back up (`..`).
fn parts(path: &Path) -> Option<Vec<OsString>> {
    if !path.has_root() {
        return None;
    }
    let names = path.components().filter_map(|part| match part {
        Component::RootDir | Component::CurDir => None,
        Component::ParentDir => Some(None),
        Component::Prefix(p) => Some(Some(match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => {
                format!("{}:", d.to_ascii_lowercase() as char).into()
            }
            Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
                let mut name = OsString::from(r"\\");
                name.push(letters(server));
                name.push("\\");
                name.push(letters(share));
                name
            }
            _ => letters(p.as_os_str()),
        })),
        Component::Normal(name) => Some(Some(letters(name))),
    });
    names.collect()
}

/// `name` as the system compares it.
fn letters(name: &OsStr) -> OsString {
    match name.to_str() {
        Some(text) if cfg!(windows) => {
            let lower: String = text.chars().flat_map(char::to_lowercase).collect();
            lower.into()
        }
        _ => name.to_os_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_goes_back_up_is_in_nothing() {
        let dir = tempfile::tempdir().unwrap();
        // `none` is not there: where `..` leads is not known.
        let path = dir.path().join("none").join("..").join("..").join("x");
        assert!(!is_named_in(&path, dir.path()));
        assert!(!is_within(Path::new("Downloads"), Path::new("")));
        assert!(!is_same_name(Path::new("x"), Path::new("x")));
    }

    #[cfg(windows)]
    #[test]
    fn names_are_compared_without_looking() {
        for (path, folder, want) in [
            (r"\\?\C:\Users\Ann\x", r"c:/users/ann", true),
            (r"\\?\UNC\NAS\films\x", r"\\nas\Films", true),
            (r"\\nas\films", r"\\nas\music", false),
            (r"C:\Übung\x", r"c:\übung", true),
            (r"C:\anna", r"C:\ann", false),
            (r"D:\ann", r"C:\ann", false),
        ] {
            let got = is_named_in(Path::new(path), Path::new(folder));
            assert_eq!(got, want, "{path} in {folder}");
        }
        assert!(!is_local(Path::new(r"\??\UNC\nas\films")));
    }
}
