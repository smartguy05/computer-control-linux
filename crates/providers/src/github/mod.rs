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
//! no connection → `Unreachable`; 5xx, 429, or a 403 that is a rate limit
//! (`x-ratelimit-remaining: 0`, `retry-after`, or a message saying so) →
//! `Busy`; 401, other 403s and 404 → `NotSetUp`; other 4xx → `Rejected`.
//! Nothing is retried here: the outbox does that.
//!
//! **Private repositories only.** Before the first request to a repository,
//! `GET /repos/{owner}/{repo}` must say `"private": true` (every fine-grained
//! token can read a repository's metadata). Otherwise nothing is sent there:
//! `NotSetUp`, "… is not private". A typo in `report.repo`, or a classic token
//! that reaches the app's own public repository, can then never publish the
//! user's words or a picture of the screen. A yes is kept for the session.

mod request;

use async_trait::async_trait;
use base64::Engine;
use cc_core::traits::{IssueRef, IssueTracker, NewIssue, SendFailure};
use cc_core::{CoreError, Result};
use reqwest::Method;
use serde_json::{Value, json};
use std::sync::Mutex;

/// The API root.
pub const API: &str = "https://api.github.com";

/// The REST API version sent with every request.
pub const API_VERSION: &str = "2022-11-28";

/// The colour new labels get (GitHub needs one): the reporter's, the marker's,
/// and versions'.
const COLOURS: [(&str, &str); 2] = [("reporter: ", "1d76db"), ("auto-report", "d93f0b")];
const OTHER_COLOUR: &str = "ededed";

/// A GitHub repository for issues, and optionally one for screenshots.
pub struct GitHub {
    token: String,
    /// `{base}/repos/{owner}/{name}`.
    issues: String,
    /// The same for the screenshots' repository, and its `owner/name`.
    files: Option<(String, String)>,
    /// Repository roots seen to be private.
    private: Mutex<Vec<String>>,
}

impl GitHub {
    /// Issues go to `repo` (`"owner/name"`), screenshots to `files_repo`
    /// (`"owner/name"`, or empty for none). `base` replaces [`API`] (tests).
    /// A `repo` that is not `owner/name` is a `CoreError::Config`.
    pub fn new(token: String, repo: &str, files_repo: &str, base: Option<String>) -> Result<Self> {
        let base = base.unwrap_or_else(|| API.to_string());
        let base = base.trim_end_matches('/');
        let Some((owner, name)) = cc_core::config::split_repo(repo) else {
            return Err(CoreError::Config(format!(
                "report.repo must be \"owner/name\", not {repo:?}"
            )));
        };
        let files = match files_repo.trim() {
            "" => None,
            other => {
                let Some((o, n)) = cc_core::config::split_repo(other) else {
                    return Err(CoreError::Config(format!(
                        "report.files_repo must be \"owner/name\" or empty, not {other:?}"
                    )));
                };
                Some((format!("{base}/repos/{o}/{n}"), format!("{o}/{n}")))
            }
        };
        Ok(Self {
            token,
            issues: format!("{base}/repos/{owner}/{name}"),
            files,
            private: Mutex::new(Vec::new()),
        })
    }

    /// `Ok` only when the repository at `root` (`…/repos/{owner}/{name}`) is
    /// private; asked once, and a yes kept.
    async fn must_be_private(&self, root: &str) -> Result<()> {
        if self.private.lock().unwrap().iter().any(|r| r == root) {
            return Ok(());
        }
        let repo = self
            .call(Method::GET, root, None, "look up the repository")
            .await?;
        if repo["private"].as_bool() != Some(true) {
            let name = root.rsplit("/repos/").next().unwrap_or(root);
            return Err(CoreError::Tracker(
                SendFailure::NotSetUp,
                format!(
                    "the GitHub repository {name} is not private: nothing is sent to it \
                     (docs/REPORTS.md)"
                ),
            ));
        }
        self.private.lock().unwrap().push(root.to_string());
        Ok(())
    }

    async fn call(
        &self,
        method: Method,
        url: &str,
        body: Option<&Value>,
        what: &str,
    ) -> Result<Value> {
        request::call(&self.token, method, url, body, what).await
    }

    /// Make sure every label in `labels` exists. `Ok(false)`: the token may not
    /// create labels (the issue is then filed without them).
    async fn ensure_labels(&self, labels: &[String]) -> Result<bool> {
        let url = format!("{}/labels", self.issues);
        for name in labels {
            let color = COLOURS
                .iter()
                .find(|(p, _)| name.starts_with(p))
                .map_or(OTHER_COLOUR, |(_, c)| c);
            let body = json!({ "name": name, "color": color });
            match request::send(&self.token, Method::POST, &url, Some(&body)).await {
                Ok(_) => {}
                // 422: it is there already.
                Err(Ok(r)) if r.status.as_u16() == 422 => {}
                Err(Ok(r)) if !r.failure.retry() => {
                    tracing::warn!(
                        "GitHub refused to create the label {name:?} (HTTP {}): filing without labels",
                        r.status
                    );
                    return Ok(false);
                }
                Err(Ok(r)) => return Err(request::error("create a label", r)),
                Err(Err(e)) => return Err(e),
            }
        }
        Ok(true)
    }
}

impl std::fmt::Debug for GitHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitHub { .. }")
    }
}

/// An issue from the API, if it is one (pull requests are skipped).
fn issue_ref(v: &Value) -> Option<IssueRef> {
    if v.get("pull_request").is_some() {
        return None;
    }
    Some(IssueRef {
        number: v["number"].as_u64()?,
        title: v["title"].as_str().unwrap_or_default().to_string(),
        labels: v["labels"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|x| x["name"].as_str().or(x.as_str()).map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        created: v["created_at"]
            .as_str()
            .and_then(|t| t.parse().ok())
            .unwrap_or(jiff::Timestamp::UNIX_EPOCH),
        url: v["html_url"].as_str().unwrap_or_default().to_string(),
    })
}

#[async_trait]
impl IssueTracker for GitHub {
    async fn find_open(&self, labels: &[String]) -> Result<Vec<IssueRef>> {
        self.must_be_private(&self.issues).await?;
        let wanted: Vec<String> = labels.iter().map(|l| request::encode(l)).collect();
        let url = format!(
            "{}/issues?labels={}&state=open&sort=created&direction=desc&per_page=50",
            self.issues,
            wanted.join(",")
        );
        let list = self.call(Method::GET, &url, None, "list issues").await?;
        Ok(list
            .as_array()
            .map(|a| a.iter().filter_map(issue_ref).collect())
            .unwrap_or_default())
    }

    async fn file(&self, issue: &NewIssue) -> Result<IssueRef> {
        self.must_be_private(&self.issues).await?;
        let labelled = self.ensure_labels(&issue.labels).await?;
        let mut body = json!({ "title": issue.title, "body": issue.body });
        if labelled {
            body["labels"] = json!(issue.labels);
        }
        let url = format!("{}/issues", self.issues);
        let made = self
            .call(Method::POST, &url, Some(&body), "open an issue")
            .await?;
        issue_ref(&made).ok_or_else(|| {
            CoreError::Tracker(
                SendFailure::Rejected,
                "GitHub's reply named no issue".into(),
            )
        })
    }

    async fn comment(&self, number: u64, body: &str) -> Result<()> {
        self.must_be_private(&self.issues).await?;
        let url = format!("{}/issues/{number}/comments", self.issues);
        self.call(
            Method::POST,
            &url,
            Some(&json!({ "body": body })),
            "add a comment",
        )
        .await
        .map(drop)
    }

    async fn attach(&self, path: &str, jpeg: &[u8]) -> Result<String> {
        let Some((root, name)) = &self.files else {
            return Err(CoreError::Tracker(
                SendFailure::NotSetUp,
                "no report.files_repo for pictures".into(),
            ));
        };
        let safe = !path.is_empty()
            && !path.contains("..")
            && path
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'));
        if !safe {
            return Err(CoreError::Tracker(
                SendFailure::Rejected,
                format!("not a picture path: {path:?}"),
            ));
        }
        self.must_be_private(root).await?;
        let url = format!("{root}/contents/{path}");
        let body = json!({
            "message": format!("Add a problem report's screenshot ({path})"),
            "content": base64::engine::general_purpose::STANDARD.encode(jpeg),
        });
        // The picture's page in the repository: it opens for whoever can see
        // the private repository. Never `download_url`, which carries a
        // temporary token for private repositories.
        let page = format!("https://github.com/{name}/blob/");
        let link = format!("{page}HEAD/{path}");
        match request::send(&self.token, Method::PUT, &url, Some(&body)).await {
            Ok(v) => Ok(v["content"]["html_url"]
                .as_str()
                .filter(|u| u.starts_with(&page) && !u.contains(['?', '#']))
                .map_or(link, str::to_string)),
            // Already there (a queued report sent again): GitHub wants its sha
            // to replace it; the picture it holds is this one.
            Err(Ok(r)) if r.status.as_u16() == 422 && r.message.contains("sha") => Ok(link),
            Err(Ok(r)) => Err(request::error("store the picture", r)),
            Err(Err(e)) => Err(e),
        }
    }
}
