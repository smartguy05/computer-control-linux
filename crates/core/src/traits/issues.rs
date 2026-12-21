//! Where problem reports are filed: an issue tracker (`cc-providers`' GitHub
//! backend; `testing::MockTracker` in tests). Only the user's spoken or typed
//! yes ever leads to a call here; the model has no way to reach it.

use crate::error::Result;
use async_trait::async_trait;
use jiff::Timestamp;

/// An issue to open.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NewIssue {
    pub title: String,
    /// Markdown.
    pub body: String,
    pub labels: Vec<String>,
}

/// An issue that exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueRef {
    pub number: u64,
    pub title: String,
    pub labels: Vec<String>,
    pub created: Timestamp,
    /// Its page, for the log and the helper (never spoken).
    pub url: String,
}

/// Why the tracker could not take a report, as the outbox needs to know it
/// (carried in [`CoreError::Tracker`](crate::CoreError::Tracker)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SendFailure {
    /// No connection, DNS, a timeout: try again later.
    Unreachable,
    /// The server is failing (5xx) or rate limited (429, or 403 with
    /// `x-ratelimit-remaining: 0`): try again later.
    Busy,
    /// Bad or missing token, no access, no such repository (401, 403, 404):
    /// retrying cannot help; the helper must fix the setup.
    NotSetUp,
    /// The report itself was refused (another 4xx): dropped.
    Rejected,
}

impl SendFailure {
    /// Whether sending again later may work.
    pub fn retry(self) -> bool {
        matches!(self, Self::Unreachable | Self::Busy)
    }
}

/// A place to file problem reports.
#[async_trait]
pub trait IssueTracker: Send + Sync {
    /// Open issues carrying every one of `labels`, newest first.
    async fn find_open(&self, labels: &[String]) -> Result<Vec<IssueRef>>;

    /// Open a new issue. Labels the tracker cannot create are left off; the
    /// title and body still carry the reporter's name.
    async fn file(&self, issue: &NewIssue) -> Result<IssueRef>;

    /// Add `body` as a comment on issue `number`.
    async fn comment(&self, number: u64, body: &str) -> Result<()>;

    /// Store a JPEG under `path` (e.g. `reports/2026-12-21/<id>.jpg`) and return
    /// a link to put in the report.
    async fn attach(&self, path: &str, jpeg: &[u8]) -> Result<String>;
}
