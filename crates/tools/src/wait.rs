//! `wait_for`: wait until a file is whole or a folder's download or copy is
//! over, for a step that needs it ("check its checksum when it is there").
//! For telling the user no step has to wait: the app does that by itself.
//!
//! It only watches names and sizes (`cc_core::traits::FolderWatcher`), and
//! only in the user's own folders and on his drives. What is not there yet is
//! waited for the whole time, not only for a moment. A file's name is
//! untrusted (it can come from a web page): the answer names only what the
//! model named itself.

use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{FolderWatcher, Tool, ToolOutput};
use cc_core::transfer::{Rules, WAIT_FOR_TOOL};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Longest wait of one call, in minutes.
pub const MAX_MINUTES: u64 = 60;
/// Without `minutes`.
pub const DEFAULT_MINUTES: u64 = 10;

pub struct WaitFor {
    pub watcher: Arc<dyn FolderWatcher>,
    pub home: Option<PathBuf>,
    pub rules: Rules,
}

/// `raw` (`~/Backup`, an absolute path) as a folder that may be watched: it
/// exists, lies in `home` or on a drive (`/media`, `/run/media`, `/mnt`), and
/// is not the app's settings. `None` otherwise.
pub fn checked_folder(_raw: &str, _home: &Path) -> Option<PathBuf> {
    todo!("which folders may be watched")
}

#[async_trait]
impl Tool for WaitFor {
    fn name(&self) -> &'static str {
        WAIT_FOR_TOOL
    }
    fn usage(&self) -> &'static str {
        r#"wait until a file is completely there, or until the download or copy into a folder is over, when your next step needs it (the app itself tells the user when a download or copy is done: never wait only for that). args: {"file":"~/Downloads/x.iso"} or {"folder":"~/Backup"}, optional "minutes":10"#
    }
    async fn run(&self, _args: serde_json::Value) -> Result<ToolOutput> {
        todo!("wait for a file or a folder")
    }
}
