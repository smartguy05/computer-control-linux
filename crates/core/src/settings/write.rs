//! Replacing the config file: checked first, a backup of the old file kept,
//! then one atomic replace.
//!
//! [`save`] refuses text that does not parse as a config, and refuses when the
//! file on disk is no longer the text the window read (someone else changed
//! it meanwhile). Nothing to change: no backup, no write. Backups sit beside
//! the file ([`backup_path`]); only the newest [`BACKUPS_KEPT`] stay.

use crate::error::Result;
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

/// Replace `path` with `text`. `read` is the text the window read (`None`:
/// there was no file).
pub fn save(path: &Path, read: Option<&str>, text: &str, now: Timestamp) -> Result<Written> {
    let _ = (path, read, text, now);
    todo!("settings: write::save")
}

/// The backup taken before `config` is replaced: beside it, named
/// `<file name>.<UTC time as YYYYMMDD-HHMMSS>.bak`
/// (`config.toml.20261221-101500.bak`), as `ccwin setup` names them.
pub fn backup_path(config: &Path, now: Timestamp) -> PathBuf {
    let _ = (config, now);
    todo!("settings: backup_path")
}
