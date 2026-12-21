//! [`MockTracker`]: an [`IssueTracker`] that records every call, can hold open
//! issues to be found, and fails the next calls as scripted.

use crate::error::{CoreError, Result};
use crate::traits::{IssueRef, IssueTracker, NewIssue, SendFailure};
use async_trait::async_trait;
use std::collections::VecDeque;
use std::sync::Mutex;

/// One call made on [`MockTracker`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerCall {
    FindOpen(Vec<String>),
    File(NewIssue),
    Comment(u64, String),
    /// The path and the picture's size.
    Attach(String, usize),
}

/// A tracker for tests.
#[derive(Default)]
pub struct MockTracker {
    calls: Mutex<Vec<TrackerCall>>,
    open: Mutex<Vec<IssueRef>>,
    /// Failures for the next calls, one each, of any kind.
    failures: Mutex<VecDeque<SendFailure>>,
    /// Every `attach` fails with this.
    attach_fails: Mutex<Option<SendFailure>>,
}

impl MockTracker {
    /// No open issues; every call works.
    pub fn new() -> Self {
        Self::default()
    }

    /// `find_open` returns `issues`.
    pub fn with_open(issues: impl IntoIterator<Item = IssueRef>) -> Self {
        let t = Self::default();
        *t.open.lock().unwrap() = issues.into_iter().collect();
        t
    }

    /// The next calls fail with `failures`, one each.
    pub fn failing(self, failures: impl IntoIterator<Item = SendFailure>) -> Self {
        self.failures.lock().unwrap().extend(failures);
        self
    }

    /// Every `attach` fails with `why`.
    pub fn no_pictures(self, why: SendFailure) -> Self {
        *self.attach_fails.lock().unwrap() = Some(why);
        self
    }

    pub fn calls(&self) -> Vec<TrackerCall> {
        self.calls.lock().unwrap().clone()
    }

    /// The issues filed, in order.
    pub fn filed(&self) -> Vec<NewIssue> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                TrackerCall::File(i) => Some(i),
                _ => None,
            })
            .collect()
    }

    /// The comments added, in order.
    pub fn comments(&self) -> Vec<(u64, String)> {
        self.calls()
            .into_iter()
            .filter_map(|c| match c {
                TrackerCall::Comment(n, b) => Some((n, b)),
                _ => None,
            })
            .collect()
    }

    fn call(&self, call: TrackerCall) -> Result<()> {
        self.calls.lock().unwrap().push(call);
        match self.failures.lock().unwrap().pop_front() {
            Some(why) => Err(CoreError::Tracker(why, format!("scripted {why:?}"))),
            None => Ok(()),
        }
    }
}

#[async_trait]
impl IssueTracker for MockTracker {
    async fn find_open(&self, labels: &[String]) -> Result<Vec<IssueRef>> {
        self.call(TrackerCall::FindOpen(labels.to_vec()))?;
        Ok(self
            .open
            .lock()
            .unwrap()
            .iter()
            .filter(|i| labels.iter().all(|l| i.labels.contains(l)))
            .cloned()
            .collect())
    }

    async fn file(&self, issue: &NewIssue) -> Result<IssueRef> {
        self.call(TrackerCall::File(issue.clone()))?;
        let number = 100 + self.filed().len() as u64;
        Ok(IssueRef {
            number,
            title: issue.title.clone(),
            labels: issue.labels.clone(),
            created: jiff::Timestamp::UNIX_EPOCH,
            url: format!("https://tracker.example/issues/{number}"),
        })
    }

    async fn comment(&self, number: u64, body: &str) -> Result<()> {
        self.call(TrackerCall::Comment(number, body.to_string()))
    }

    async fn attach(&self, path: &str, jpeg: &[u8]) -> Result<String> {
        self.call(TrackerCall::Attach(path.to_string(), jpeg.len()))?;
        if let Some(why) = *self.attach_fails.lock().unwrap() {
            return Err(CoreError::Tracker(why, "no pictures".into()));
        }
        Ok(format!("https://files.example/{path}"))
    }
}
