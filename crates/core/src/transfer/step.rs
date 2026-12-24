//! Which steps start a download or a copy.

use super::Kind;
use crate::action::Action;

/// What a step starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub kind: Kind,
    /// The folder it names, as written (`~/Backup`); `None`: his downloads
    /// folder. The model's words: check it before watching it.
    pub folder: Option<String>,
}

/// Whether `action` starts a download or a copy: a click or key that downloads
/// or saves (also one on a link named by its file), a page opened at a file's
/// link, a typed command that fetches, copies or unpacks, or a step that says so
/// (`Action::saves_to`). Not one that only looks at a download, its page, its
/// folder or its progress, or ends it. Only ever watches a folder.
pub fn starts(_action: &Action) -> Option<Start> {
    todo!("which steps start a download or a copy")
}
