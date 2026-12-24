//! Telling him when a download or a copy is really done (the owner,
//! 2026-12-24: "the goal is to get better notifications when done").
//!
//! From the step that starts one (`cc_core::transfer::starts`) a
//! [`FolderWatcher`] tells what happens to its files and a
//! `cc_core::transfer::Tracker` when it is over. Until then the end line of
//! the turn, or of the background task, is held; then he is told once
//! ([`words`]): aloud, in a desktop notification and in the panel. No model is
//! asked and nothing is watched otherwise.

pub mod words;

use cc_core::traits::FolderWatcher;
use cc_core::transfer::Rules;
use std::path::PathBuf;
use std::sync::Arc;

/// What the session needs to hear of a download's end
/// ([`Parts::with_transfers`](crate::Parts::with_transfers)). Without it (a
/// platform that has no watcher) every end line is said at once, as before.
#[derive(Clone)]
pub struct TransferHost {
    pub watcher: Arc<dyn FolderWatcher>,
    /// Where downloads land when the step names no folder.
    pub folders: Vec<PathBuf>,
    /// His own folders.
    pub home: Option<PathBuf>,
    /// `None`: the usual ones, with `background.stall_minutes`.
    pub rules: Option<Rules>,
}

impl TransferHost {
    /// On this computer: his downloads folder, as the back desk's browser
    /// uses it too (`cc_tools::handoff::result::download_dirs`).
    pub fn new(watcher: Arc<dyn FolderWatcher>) -> Self {
        Self {
            watcher,
            folders: cc_tools::handoff::result::download_dirs(),
            home: cc_core::home::home_dir(),
            rules: None,
        }
    }
}
