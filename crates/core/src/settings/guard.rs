//! The config folder is the user's: no model-visible path may open, read or
//! write it. The `open` tool asks [`is_private_path`] before it opens anything.

use std::path::Path;

/// Whether `path` is the config file, its folder or anything in it (its
/// backups); `..` and `~/` are resolved first.
pub fn is_private_path(path: &Path) -> bool {
    let _ = path;
    todo!("settings: guard::is_private_path")
}
