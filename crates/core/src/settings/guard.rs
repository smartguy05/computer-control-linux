//! The config folder is the user's: no model-visible path may open, read or
//! write it. The `open` tool asks [`is_private_path`] before it opens anything.

use std::path::{Component, Path, PathBuf};

/// Whether `path` is the config file, its folder or anything in it (its
/// backups); `..` and `~/` are resolved first.
pub fn is_private_path(path: &Path) -> bool {
    let path = resolved(path);
    let mut private: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = crate::config::config_dir() {
        private.push(resolved(&dir));
    }
    let file = crate::config::config_path().ok().map(|f| resolved(&f));
    let inside = |p: &Path| private.iter().any(|dir| p.starts_with(dir));
    if inside(&path) {
        return true;
    }
    // The file named by `<APP>_CONFIG`, wherever it is, and its backups.
    if let Some(file) = file {
        if path == file {
            return true;
        }
        if let (Some(dir), Some(name), Some(here)) = (
            file.parent(),
            file.file_name().and_then(|n| n.to_str()),
            path.file_name().and_then(|n| n.to_str()),
        ) && path.parent() == Some(dir)
            && here.starts_with(&format!("{name}."))
        {
            return true;
        }
    }
    false
}

/// `~/` expanded, `.` and `..` resolved by the names, then symlinks followed
/// as far as the path exists.
fn resolved(path: &Path) -> PathBuf {
    let path = match path.to_str() {
        Some(text) => crate::home::expand_home(text),
        None => path.to_path_buf(),
    };
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    // The longest part that exists, with its links followed, then the rest.
    let mut existing = out.clone();
    let mut rest = Vec::new();
    while !existing.as_os_str().is_empty() {
        if let Ok(real) = std::fs::canonicalize(&existing) {
            let mut full = real;
            for part in rest.iter().rev() {
                full.push(part);
            }
            return full;
        }
        match existing.file_name() {
            Some(name) => rest.push(name.to_os_string()),
            None => break,
        }
        existing.pop();
    }
    out
}
