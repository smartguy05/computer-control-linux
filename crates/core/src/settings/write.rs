//! Replacing the config file: checked first, a backup of the old file kept,
//! then one atomic replace.
//!
//! [`save`] refuses text that does not parse as a config, and refuses when the
//! file on disk is no longer the text the window read (someone else changed
//! it meanwhile). Nothing to change: no backup, no write. Backups sit beside
//! the file ([`backup_path`]; a second one in the same second gets `-1`,
//! `-2`, …); only the newest [`BACKUPS_KEPT`] stay. A config file that is a
//! link (a dotfiles folder) is replaced at its target: the link stays.

use crate::error::{CoreError, Result};
use jiff::Timestamp;
use std::path::{Path, PathBuf};

/// How many backups of the config file are kept.
pub const BACKUPS_KEPT: usize = 5;

/// What [`save`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// Replaced (or made); `backup` holds the old file when there was one.
    Saved { backup: Option<PathBuf> },
    /// The file already says exactly this.
    Unchanged,
}

/// Said when the file on disk is not the one the window read.
pub const CHANGED: &str = "the settings file was changed somewhere else since this window \
     opened it; close the window and open it again to see those changes";

/// Replace `path` with `text`. `read` is the text the window read (`None`:
/// there was no file).
pub fn save(path: &Path, read: Option<&str>, text: &str, now: Timestamp) -> Result<Written> {
    super::edit::validate(text)?;
    let on_disk = match std::fs::read_to_string(path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    if on_disk.as_deref() != read {
        return Err(CoreError::Config(CHANGED.into()));
    }
    if on_disk.as_deref() == Some(text) {
        return Ok(Written::Unchanged);
    }
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let backup = match &on_disk {
        Some(old) => {
            let backup = free_backup_path(path, now);
            std::fs::write(&backup, old)?;
            Some(backup)
        }
        None => None,
    };
    replace(&target(path), text)?;
    prune(path);
    Ok(Written::Saved { backup })
}

/// The file to replace: a link's target (followed to the end), else `path`.
fn target(path: &Path) -> PathBuf {
    let is_link = std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    match is_link.then(|| std::fs::canonicalize(path)) {
        Some(Ok(real)) => real,
        _ => path.to_path_buf(),
    }
}

/// [`backup_path`], or with `-1`, `-2`, … after the highest count of that
/// second already there (two saves in one second keep both, in order).
fn free_backup_path(config: &Path, now: Timestamp) -> PathBuf {
    let stamp = now.strftime("%Y%m%d-%H%M%S").to_string();
    let last = backups(config)
        .into_iter()
        .filter(|((s, _), _)| *s == stamp)
        .map(|((_, n), _)| n)
        .max();
    match last {
        None => backup_path(config, now),
        Some(n) => config.with_file_name(format!("{}.{stamp}-{}.bak", file_name(config), n + 1)),
    }
}

/// Write `text` beside `path`, then rename it over `path` in one step.
fn replace(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let name = file_name(path);
    let temp = path.with_file_name(format!(".{name}.saving"));
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&temp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        if let Ok(old) = std::fs::metadata(path) {
            std::fs::set_permissions(&temp, old.permissions())?;
        }
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    Ok(result?)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config.toml".into())
}

/// The backup taken before `config` is replaced: beside it, named
/// `<file name>.<UTC time as YYYYMMDD-HHMMSS>.bak`
/// (`config.toml.20261221-101500.bak`), as `ccwin setup` names them.
pub fn backup_path(config: &Path, now: Timestamp) -> PathBuf {
    let name = file_name(config);
    config.with_file_name(format!("{name}.{}.bak", now.strftime("%Y%m%d-%H%M%S")))
}

/// Keep only the newest [`BACKUPS_KEPT`] backups of `config`.
fn prune(config: &Path) {
    let mut backups = backups(config);
    backups.sort();
    let extra = backups.len().saturating_sub(BACKUPS_KEPT);
    for (_, old) in &backups[..extra] {
        let _ = std::fs::remove_file(old);
    }
}

/// The backups of `config` beside it, each with its place in time.
fn backups(config: &Path) -> Vec<((String, u32), PathBuf)> {
    let name = file_name(config);
    let dir = match config.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.flatten()
        .map(|e| e.path())
        .filter_map(|p| {
            let order = p
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix(&format!("{name}.")))
                .and_then(|n| n.strip_suffix(".bak"))
                .and_then(order)?;
            Some((order, p))
        })
        .collect()
}

/// A backup's place in time: `YYYYMMDD-HHMMSS`, then its count within that
/// second (`-1`, `-2`, …; none is 0).
fn order(s: &str) -> Option<(String, u32)> {
    let (stamp, n) = match s.get(15..) {
        Some("") => (s, 0),
        Some(rest) => (&s[..15], rest.strip_prefix('-')?.parse().ok()?),
        None => return None,
    };
    is_stamp(stamp).then(|| (stamp.to_string(), n))
}

/// `YYYYMMDD-HHMMSS`.
fn is_stamp(s: &str) -> bool {
    s.len() == 15
        && s.char_indices()
            .all(|(i, c)| if i == 8 { c == '-' } else { c.is_ascii_digit() })
}
