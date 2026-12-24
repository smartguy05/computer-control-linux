//! [`FolderWatcher`] on inotify: what the kernel says of the files in a
//! folder. Names, sizes and times only. A watch is one inotify instance, gone
//! with its [`FolderWatch`]; without one nothing here runs.

use cc_core::Result;
use cc_core::traits::{FolderWatch, FolderWatcher};
use std::path::{Path, PathBuf};

/// Watches folders of this computer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Folders;

impl FolderWatcher for Folders {
    fn watch(&self, _folders: &[PathBuf]) -> Result<FolderWatch> {
        todo!("an inotify watch")
    }

    fn free_space(&self, _folder: &Path) -> Option<u64> {
        todo!("the room left there")
    }
}
