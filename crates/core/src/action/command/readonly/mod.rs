//! Whether a typed line only looks: every command in it is on an explicit
//! allow-list of programs and options that read, list, verify or show a folder.
//! Used to run its Enter without a review (`risk::risky_review_after`), so it
//! fails closed: anything it does not recognise is not read-only, whatever
//! [`super::describe`] can say about it.
//!
//! The rules are fixed by `readonly_tests.rs`. Nothing here reads the model's
//! wording; the disk is only asked whether a path is a folder.

mod lex;
mod places;
mod tools;

pub use places::{is_folder_path, is_new_file_path, is_web_page};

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
            // A link to nothing: writing to it would make a file elsewhere.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                match std::fs::symlink_metadata(path) {
                    Ok(_) => Entry::Unknown,
                    Err(_) => Entry::Missing,
                }
            }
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

/// Programs that do one job and end, leaving the same shell at an empty line.
/// Not here: what may take the keyboard (an editor, `sudo`'s password, `ssh`)
/// or change what a later command means (`alias`, `source`, an assignment).
const ONE_JOB: &[&str] = &[
    "wget", "curl", "mkdir", "cp", "mv", "rm", "rmdir", "touch", "tar", "unzip", "echo",
];

/// The line's pipelines, when it is short enough and all of it is plain.
fn plain(line: &str) -> Option<Vec<lex::Pipeline>> {
    if line.chars().count() > MAX_CHARS {
        return None;
    }
    lex::pipelines(line)
}

/// Whether every command of `line` only looks.
pub fn is_read_only(line: &str, local: Local<'_>) -> bool {
    plain(line).is_some_and(|pipelines| {
        pipelines.iter().all(|p| {
            p.iter()
                .enumerate()
                .all(|(i, c)| tools::only_looks(c, p.get(i + 1), local))
        })
    })
}

/// Whether, once `line` has run (it was read-only, or he allowed it), the
/// next typing starts on an empty line of the same shell.
pub fn returns_to_the_prompt(line: &str, local: Local<'_>) -> bool {
    plain(line).is_some_and(|pipelines| {
        pipelines.iter().all(|p| {
            p.iter().enumerate().all(|(i, c)| {
                !tools::opens_a_window(c)
                    && (tools::only_looks(c, p.get(i + 1), local)
                        || c.words
                            .first()
                            .is_some_and(|w| !w.quoted && ONE_JOB.contains(&w.text.as_str())))
            })
        })
    })
}
