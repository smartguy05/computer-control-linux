//! Whether a typed line only looks: every command in it is on an explicit
//! allow-list of programs and options that read, list, verify or show a folder.
//! Used to run its Enter without a review (`risk::risky_review_after`), so it
//! fails closed: anything it does not recognise is not read-only, whatever
//! [`super::describe`] can say about it.
//!
//! The rules are fixed by `readonly_tests.rs`. Nothing here reads the model's
//! wording; the disk is only asked whether a path is a folder.

use std::path::Path;

/// The longest line looked at; a longer one is never read-only.
pub const MAX_CHARS: usize = 1024;

/// What a path is on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Folder,
    /// Anything that exists and is not a folder.
    File,
    Missing,
    /// It could not be looked at (no permission): treated as the worst.
    Unknown,
}

/// The seam to the file system.
pub trait Disk: Send + Sync {
    /// What `path` (absolute) is, links followed.
    fn entry(&self, path: &Path) -> Entry;
}

/// The computer's own file system.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealDisk;

impl Disk for RealDisk {
    fn entry(&self, path: &Path) -> Entry {
        match std::fs::metadata(path) {
            Ok(m) if m.is_dir() => Entry::Folder,
            Ok(_) => Entry::File,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Entry::Missing,
            Err(_) => Entry::Unknown,
        }
    }
}

/// Where paths are looked up: his home folder (for `~`) and the disk.
#[derive(Clone, Copy)]
pub struct Local<'a> {
    pub home: Option<&'a Path>,
    pub disk: &'a dyn Disk,
}

/// Whether every command of `line` only looks. Not implemented yet: nothing is
/// (every Enter after typing asks).
pub fn is_read_only(_line: &str, _local: Local<'_>) -> bool {
    false
}
