//! Problem reports as GitHub issues ([`IssueTracker`]), over the REST API:
//! `POST /repos/{owner}/{repo}/labels` (each label; "already exists" is fine;
//! if creating labels is refused the issue is filed without them),
//! `POST …/issues`, `GET …/issues?labels=…&state=open` (pull requests are
//! skipped), `POST …/issues/{n}/comments`, and, for screenshots,
//! `PUT /repos/{owner}/{files_repo}/contents/{path}` in a separate private
//! repository (the issues API cannot take images).
//!
//! Every request sends `Accept: application/vnd.github+json`,
//! `X-GitHub-Api-Version: 2022-11-28`, the app's user agent and the token in
//! `Authorization: Bearer …` only. The token never appears in an error, a log
//! line or `Debug`. Failures are `CoreError::Tracker` with a [`SendFailure`]:
//! no connection → `Unreachable`; 5xx, 429, or 403 with
//! `x-ratelimit-remaining: 0` → `Busy`; 401, other 403s and 404 → `NotSetUp`;
//! other 4xx → `Rejected`. Nothing is retried here: the outbox does that.

use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{IssueRef, IssueTracker, NewIssue, SendFailure};

/// The API root.
pub const API: &str = "https://api.github.com";

/// The REST API version sent with every request.
pub const API_VERSION: &str = "2022-11-28";

/// A GitHub repository for issues, and optionally one for screenshots.
pub struct GitHub {
    #[allow(dead_code)]
    token: String,
}

impl GitHub {
    /// Issues go to `repo` (`"owner/name"`), screenshots to `files_repo`
    /// (`"owner/name"`, or empty for none). `base` replaces [`API`] (tests).
    /// A `repo` that is not `owner/name` is a `CoreError::Config`.
    pub fn new(token: String, repo: &str, files_repo: &str, base: Option<String>) -> Result<Self> {
        let _ = (repo, files_repo, base, SendFailure::Busy);
        Ok(Self { token })
    }
}

impl std::fmt::Debug for GitHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitHub { .. }")
    }
}

#[async_trait]
impl IssueTracker for GitHub {
    async fn find_open(&self, labels: &[String]) -> Result<Vec<IssueRef>> {
        let _ = labels;
        todo!("problem reports: GitHub find_open")
    }

    async fn file(&self, issue: &NewIssue) -> Result<IssueRef> {
        let _ = issue;
        todo!("problem reports: GitHub file")
    }

    async fn comment(&self, number: u64, body: &str) -> Result<()> {
        let _ = (number, body);
        todo!("problem reports: GitHub comment")
    }

    async fn attach(&self, path: &str, jpeg: &[u8]) -> Result<String> {
        let _ = (path, jpeg);
        todo!("problem reports: GitHub attach")
    }
}
