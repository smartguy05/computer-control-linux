//! Adding to an open issue instead of opening the same one again: an open issue
//! with the labels `auto-report` and `reporter: <name>`, the same short reason
//! in its title (`[<name>] <reason>:`) and opened in the last [`DAYS`] days.

use super::build::{AUTO_LABEL, Report};
use crate::traits::IssueRef;
use jiff::Timestamp;

/// How old an open issue may be to take another report as a comment.
pub const DAYS: i64 = 7;

/// The issue `report` belongs to, among `open`, if any (the newest).
pub fn duplicate(open: &[IssueRef], report: &Report, now: Timestamp) -> Option<u64> {
    let prefix = title_prefix(&report.title)?;
    let since = now - jiff::SignedDuration::from_hours(24 * DAYS);
    let reporter = report.reporter_label()?;
    open.iter()
        .filter(|i| i.labels.iter().any(|l| l == AUTO_LABEL))
        .filter(|i| i.labels.iter().any(|l| l == reporter))
        .filter(|i| i.created >= since)
        .filter(|i| title_prefix(&i.title) == Some(prefix))
        .max_by_key(|i| i.created)
        .map(|i| i.number)
}

/// `[<name>] <reason>:` of a report's title.
fn title_prefix(title: &str) -> Option<&str> {
    let close = title.find("] ")?;
    let colon = close + title[close..].find(':')?;
    title.starts_with('[').then(|| &title[..=colon])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(days: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000 + days * 86_400).unwrap()
    }

    fn report() -> Report {
        Report {
            title: "[Grandpa] keeps failing: open my email".into(),
            body: "body".into(),
            labels: vec![
                "reporter: Grandpa".into(),
                AUTO_LABEL.into(),
                "v0.1.0".into(),
            ],
        }
    }

    fn issue(number: u64, title: &str, labels: &[&str], day: i64) -> IssueRef {
        IssueRef {
            number,
            title: title.into(),
            labels: labels.iter().map(|l| l.to_string()).collect(),
            created: at(day),
            url: format!("https://github.com/helper/reports/issues/{number}"),
        }
    }

    const LABELS: &[&str] = &["reporter: Grandpa", AUTO_LABEL, "v0.0.9"];

    #[test]
    fn the_same_trouble_this_week_is_a_duplicate() {
        let open = [
            issue(3, "[Grandpa] keeps failing: read the news", LABELS, 2),
            issue(5, "[Grandpa] keeps failing: open my email", LABELS, 5),
        ];
        assert_eq!(duplicate(&open, &report(), at(9)), Some(5), "the newest");
    }

    #[test]
    fn an_old_issue_another_reason_or_other_labels_are_not() {
        let r = report();
        let old = [issue(3, "[Grandpa] keeps failing: x", LABELS, 0)];
        assert_eq!(duplicate(&old, &r, at(DAYS + 1)), None, "too old");
        let other = [issue(3, "[Grandpa] crashed: x", LABELS, 0)];
        assert_eq!(duplicate(&other, &r, at(1)), None, "another reason");
        let someone = [issue(
            3,
            "[Grandpa] keeps failing: x",
            &["reporter: Grandma", AUTO_LABEL],
            0,
        )];
        assert_eq!(duplicate(&someone, &r, at(1)), None, "another reporter");
        let manual = [issue(
            3,
            "[Grandpa] keeps failing: x",
            &["reporter: Grandpa"],
            0,
        )];
        assert_eq!(duplicate(&manual, &r, at(1)), None, "not an auto-report");
        assert_eq!(duplicate(&[], &r, at(1)), None);
    }
}
