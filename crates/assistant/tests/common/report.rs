//! What a problem-report session test finds on disk and on screen before it
//! starts: `[report]`, the outbox's memory of a "no", reports already waiting,
//! a hidden app.

use super::Setup;
use cc_core::config::Config;
use cc_core::privacy::Policy;
use cc_core::report::{MAX_AGE, Outbox, Remembered, Report};
use cc_core::testing::MockDesktop;
use cc_core::traits::SendFailure;
use jiff::{SignedDuration, Timestamp};
use std::path::Path;
use std::sync::Arc;

/// The hidden app's desktop ID and name ([`Setup::hidden_app`]).
pub const HIDDEN_ID: &str = "org.example.Bank";
pub const HIDDEN_NAME: &str = "Bank";

/// The outbox in `dir`, as `setup` says it was left by an earlier run.
pub fn seed(setup: &Setup, dir: &Path) {
    let outbox = Outbox::open(&dir.join("reports"));
    let now = Timestamp::now();
    if setup.declined_before {
        let kept = Remembered {
            quiet_until: Some(now + SignedDuration::from_hours(5)),
            offers: vec![now - SignedDuration::from_hours(1)],
        };
        outbox.remember(&kept).unwrap();
    }
    for (n, age) in setup.queued.iter().enumerate() {
        let report = Report {
            title: format!("[Grandpa] keeps failing: queued {n}"),
            body: "It went wrong.".into(),
            labels: vec!["reporter: Grandpa".into(), "auto-report".into()],
        };
        let id = outbox.push(&report, None, now - *age).unwrap();
        // Over a week old: its last try, after the week, failed and its
        // wait is over (it is given up at the next flush).
        if *age >= MAX_AGE {
            let tried = now - SignedDuration::from_mins(6 * 60 + 1);
            outbox.failed(&id, SendFailure::Unreachable, tried).unwrap();
        }
    }
}

/// `[report]` as `setup` asks: on with repo `helper/reports`, reporter
/// "Grandpa" and helper "Anthony"; a files repository; `max_per_day`.
pub fn configure(setup: &Setup, cfg: &mut Config) {
    if setup.report {
        cfg.report.enabled = true;
        cfg.report.repo = "helper/reports".into();
        cfg.report.reporter = "Grandpa".into();
        cfg.report.helper_name = "Anthony".into();
    }
    if setup.files_repo {
        cfg.report.files_repo = "helper/report-files".into();
    }
    if let Some(n) = setup.max_per_day {
        cfg.report.max_per_day = n;
    }
}

/// The privacy policy and the desktop: with [`Setup::hidden_app`], an app
/// marked sensitive covers half the screen; with [`Setup::blocked`], the
/// screen cannot be seen.
pub fn screen(setup: &Setup) -> (Arc<Policy>, Arc<MockDesktop>) {
    if let Some(reason) = setup.blocked {
        (
            Arc::new(Policy::new(&[], None)),
            Arc::new(MockDesktop::with_blocked(reason)),
        )
    } else if setup.hidden_app {
        let policy = Arc::new(Policy::new(&[HIDDEN_ID.to_string()], None));
        let desktop = MockDesktop::with_hidden(policy.clone(), HIDDEN_ID, HIDDEN_NAME);
        (policy, Arc::new(desktop))
    } else {
        let desktop = match setup.focused {
            Some((app, title)) => MockDesktop::with_focused(app, title),
            None => MockDesktop::default(),
        };
        (Arc::new(Policy::new(&[], None)), Arc::new(desktop))
    }
}
