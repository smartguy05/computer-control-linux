//! Which steps start a download or a copy.

use super::Kind;
use crate::action::risk::{begins_download, is_typed_file_link};
use crate::action::{Action, ActionKind, command};

/// What a step starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub kind: Kind,
    /// The folder it names, as written (`~/Backup`); `None`: his downloads
    /// folder. The model's words: check it before watching it.
    pub folder: Option<String>,
}

/// Whether `action` types a file's link and nothing else: once Enter opens it
/// the browser saves the file, as it does for a click.
pub fn is_link(action: &Action) -> bool {
    action.action == ActionKind::Type && action.text.as_deref().is_some_and(is_typed_file_link)
}

/// Whether `action` starts a download or a copy: a click or key that downloads
/// or saves (also one on a link named by its file), a page opened at a file's
/// link (one typed too), a typed command that fetches, copies or unpacks, or a step that says so
/// (`Action::saves_to`). Not one that only looks at a download, its page, its
/// folder or its progress, or ends it. Only ever watches a folder.
pub fn starts(action: &Action) -> Option<Start> {
    let begins = match action.action {
        ActionKind::Click | ActionKind::Key | ActionKind::Tool => {
            begins_download(action).then_some((Kind::Download, None))
        }
        ActionKind::Type => {
            let link = is_link(action).then_some((Kind::Download, None));
            link.or_else(|| command::transfer(action.text.as_deref().unwrap_or("")))
        }
        _ => return None,
    };
    let said = action.saves_to.as_deref().map(str::trim);
    match said.filter(|f| !f.is_empty()) {
        Some(folder) => Some(Start {
            kind: begins.map_or(Kind::Copy, |(kind, _)| kind),
            folder: Some(folder.to_string()),
        }),
        None => begins.map(|(kind, folder)| Start { kind, folder }),
    }
}
