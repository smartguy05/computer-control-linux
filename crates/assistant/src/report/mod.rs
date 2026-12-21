//! Problem reports, the half with a voice (the pure half is `cc_core::report`).
//! When the trouble detector offers, or the user asks ("report a problem",
//! "tell Anthony it's broken"), the assistant asks aloud whether to tell the
//! helper, and only on a clear yes files an issue in the helper's private
//! repository. A screenshot is a second question, each time.
//!
//! **Consent fails safe**, exactly like spoken approvals: the answer is read
//! with `interpret_for` at `Risk::Normal` through `approve::converse`; Stop,
//! Skip, an unclear answer, silence, a Whisper silence artefact, a timeout or
//! no microphone or speaker all mean nothing is sent. With voice available the
//! question is asked aloud whatever `control.approve_by` says (this sends data
//! off the machine); with the voice off it is a card with Send / Don't send
//! (`UiEvent::HandOff`, buttons [`SEND_BUTTON`] and [`SKIP_BUTTON`]).
//!
//! **The model can never cause a report**, word it, attach to it or answer its
//! questions: there is no tool for it, and nothing from tool output, page text
//! or a model reply reaches the detector's complaint check, the direct-request
//! match or the answer. Only the user's own submitted words and microphone do.
//!
//! - `ask.rs`: the questions, the lines said afterwards, and [`agree`].
//! - `consent.rs`: where they are asked (aloud, or a card) and the Stop key.
//! - `reporter.rs`: when to offer; `follow.rs`: the turns it follows;
//!   `exchange.rs`: one report's questions, sending and the lines after.
//! - `preview.rs`: `<app> report --dry-run "<what happened>"` (no voice).

mod ask;
mod consent;
mod exchange;
mod facts;
mod follow;
mod preview;
mod reporter;
mod send;

#[cfg(test)]
mod ask_tests;

pub use ask::{
    NOT_SET_UP_LINE, PICTURE_DECLINED_LINE, QUEUED_LINE, SEND_BUTTON, SKIP_BUTTON, agree,
    no_room_line, offer_question, picture_question, sent_line, waiting_line,
};
pub use consent::CARD_BASE;

/// Whether card `id` asks about a problem report.
pub fn owns_card(id: u64) -> bool {
    Consent::owns(id)
}
pub(crate) use consent::Consent;
pub use preview::{helper_report, preview, show};
pub use reporter::{Elsewhere, Reporter};
pub use send::{GAVE_UP_NOTICE, NOT_SENT_LINE, NOT_SET_UP_NOTICE};

use cc_core::config::Config;
use cc_core::traits::IssueTracker;
use std::path::PathBuf;
use std::sync::Arc;

/// What the binary knows about itself, for reports: its version
/// (`CARGO_PKG_VERSION` of the binary) and its log file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    pub version: String,
    /// The log file, when there is one (its tail goes in the report).
    pub log: Option<PathBuf>,
}

/// Where reports go and wait. Tests put a `cc_core::testing::MockTracker` and
/// a temporary folder here (`Parts::reports`); otherwise the session builds
/// the GitHub tracker from `[report]` and the token, and queues in the data
/// folder.
#[derive(Clone)]
pub struct ReportHost {
    pub tracker: Arc<dyn IssueTracker>,
    /// The outbox's folder.
    pub dir: PathBuf,
}

/// Whether the session builds a reporter at all (`report.enabled`). The
/// default config builds none and sends nothing.
pub fn wanted(cfg: &Config) -> bool {
    cfg.report.enabled
}

/// What is wrong with the setup, for the helper, when reports are on but
/// cannot be sent (`repo` is not `owner/name`, or no token); `None` when they
/// are off or ready.
pub fn setup_problem(cfg: &Config, has_token: bool) -> Option<String> {
    let r = &cfg.report;
    if !r.enabled {
        return None;
    }
    let app = cc_core::app::current();
    if r.repo_parts().is_none() {
        return Some(
            "Problem reports are on, but report.repo is not set to \"owner/name\" of a private \
             GitHub repository (see docs/REPORTS.md)."
                .to_string(),
        );
    }
    if !r.files_repo.trim().is_empty() && !r.pictures() {
        return Some(format!(
            "Problem reports: report.files_repo {:?} is not \"owner/name\"; leave it empty for no pictures.",
            r.files_repo
        ));
    }
    if !has_token {
        return Some(format!(
            "Problem reports are on, but there is no GitHub token: run `{}` or set {}.",
            app.command("key set github"),
            app.secret_var("github")
        ));
    }
    None
}
