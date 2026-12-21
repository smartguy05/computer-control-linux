//! What a problem-report session test finds on disk and on screen before it
//! starts: the outbox's memory of a "no", reports already waiting, a hidden app.

use super::Setup;
use cc_core::privacy::Policy;
use cc_core::report::{Outbox, Remembered, Report};
use cc_core::testing::MockDesktop;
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
        outbox.push(&report, None, now - *age).unwrap();
    }
}

/// The privacy policy and the desktop: with [`Setup::hidden_app`], an app
/// marked sensitive covers half the screen.
pub fn screen(setup: &Setup) -> (Arc<Policy>, Arc<MockDesktop>) {
    if setup.hidden_app {
        let policy = Arc::new(Policy::new(&[HIDDEN_ID.to_string()], None));
        let desktop = MockDesktop::with_hidden(policy.clone(), HIDDEN_ID, HIDDEN_NAME);
        (policy, Arc::new(desktop))
    } else {
        (
            Arc::new(Policy::new(&[], None)),
            Arc::new(MockDesktop::default()),
        )
    }
}
