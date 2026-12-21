//! Sending one report through an [`IssueTracker`]: the picture first (if any;
//! a picture that cannot be stored never holds the text back), then a comment
//! on the open issue it duplicates, or a new issue.

use super::build::{AUTO_LABEL, Report};
use super::duplicate::duplicate;
use crate::error::Result;
use crate::traits::IssueTracker;
use jiff::Timestamp;

/// Where a report went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivered {
    /// A new issue, by number.
    Filed(u64),
    /// A comment on this open issue.
    Added(u64),
}

/// Where the picture of report `id` is stored: `reports/<YYYY-MM-DD>/<id>.jpg`
/// (the UTC date of `now`).
pub fn picture_path(id: &str, now: Timestamp) -> String {
    let date = now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
    format!("reports/{date}/{id}.jpg")
}

/// Send `report` (with `picture`, a JPEG, stored as report `id`). Errors are
/// `CoreError::Tracker` with the reason, for the outbox.
pub async fn deliver(
    tracker: &dyn IssueTracker,
    report: &Report,
    id: &str,
    picture: Option<&[u8]>,
    now: Timestamp,
) -> Result<Delivered> {
    let report = match picture {
        None => report.clone(),
        Some(jpeg) => {
            let path = picture_path(id, now);
            match tracker.attach(&path, jpeg).await {
                Ok(link) => report.with_picture(Some(&link), &path),
                Err(e) => {
                    tracing::warn!("the report's picture could not be stored: {e}");
                    report.with_picture(None, &path)
                }
            }
        }
    };
    let mut labels: Vec<String> = report
        .reporter_label()
        .map(str::to_string)
        .into_iter()
        .collect();
    labels.push(AUTO_LABEL.to_string());
    let open = tracker.find_open(&labels).await?;
    if let Some(number) = duplicate(&open, &report, now) {
        let body = format!("### It happened again: {}\n\n{}", report.title, report.body);
        tracker.comment(number, &body).await?;
        return Ok(Delivered::Added(number));
    }
    let filed = tracker.file(&report.issue()).await?;
    Ok(Delivered::Filed(filed.number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreError;
    use crate::testing::{MockTracker, TrackerCall};
    use crate::traits::{IssueRef, SendFailure};

    fn now() -> Timestamp {
        "2026-12-21T10:00:00Z".parse().unwrap()
    }

    fn report() -> Report {
        Report {
            title: "[Grandpa] keeps failing: open my email".into(),
            body: "It went wrong twice.".into(),
            labels: vec![
                "reporter: Grandpa".into(),
                AUTO_LABEL.into(),
                "v0.1.0".into(),
            ],
        }
    }

    fn open_issue(number: u64) -> IssueRef {
        IssueRef {
            number,
            title: "[Grandpa] keeps failing: read the news".into(),
            labels: report().labels,
            created: "2026-12-19T10:00:00Z".parse().unwrap(),
            url: String::new(),
        }
    }

    #[test]
    fn pictures_are_filed_by_date_and_id() {
        assert_eq!(picture_path("r-42", now()), "reports/2026-12-21/r-42.jpg");
    }

    #[tokio::test]
    async fn a_new_trouble_opens_an_issue_with_its_labels() {
        let t = MockTracker::new();
        let got = deliver(&t, &report(), "r-1", None, now()).await.unwrap();
        assert!(matches!(got, Delivered::Filed(_)));
        assert_eq!(
            t.calls()[0],
            TrackerCall::FindOpen(vec!["reporter: Grandpa".into(), AUTO_LABEL.into()]),
            "duplicates are looked for by the reporter and auto-report labels"
        );
        let filed = t.filed();
        assert_eq!(filed.len(), 1);
        assert_eq!(filed[0], report().issue());
    }

    #[tokio::test]
    async fn the_same_trouble_this_week_is_added_as_a_comment() {
        let t = MockTracker::with_open([open_issue(7)]);
        let got = deliver(&t, &report(), "r-1", None, now()).await.unwrap();
        assert_eq!(got, Delivered::Added(7));
        assert!(t.filed().is_empty(), "no second issue");
        let comments = t.comments();
        assert_eq!(comments.len(), 1);
        assert!(comments[0].1.contains("It went wrong twice."));
    }

    #[tokio::test]
    async fn a_picture_is_attached_first_and_linked() {
        let t = MockTracker::new();
        deliver(&t, &report(), "r-9", Some(&[1, 2, 3]), now())
            .await
            .unwrap();
        assert_eq!(
            t.calls()[0],
            TrackerCall::Attach("reports/2026-12-21/r-9.jpg".into(), 3)
        );
        let body = &t.filed()[0].body;
        assert!(
            body.contains("https://files.example/reports/2026-12-21/r-9.jpg"),
            "{body}"
        );
    }

    #[tokio::test]
    async fn a_picture_that_cannot_be_stored_never_holds_the_text_back() {
        for why in [SendFailure::NotSetUp, SendFailure::Busy] {
            let t = MockTracker::new().no_pictures(why);
            let got = deliver(&t, &report(), "r-9", Some(&[1, 2, 3]), now()).await;
            assert!(matches!(got, Ok(Delivered::Filed(_))), "{why:?}: {got:?}");
            let body = &t.filed()[0].body;
            assert!(body.to_lowercase().contains("picture"), "{body}");
        }
    }

    #[tokio::test]
    async fn failures_come_back_with_their_reason() {
        let t = MockTracker::new().failing([SendFailure::Unreachable]);
        let got = deliver(&t, &report(), "r-1", None, now()).await;
        assert!(
            matches!(got, Err(CoreError::Tracker(SendFailure::Unreachable, _))),
            "{got:?}"
        );
        assert!(t.filed().is_empty());
    }
}
