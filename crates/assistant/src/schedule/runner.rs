//! Finds what is due. Looks at the wall clock every few seconds instead of sleeping
//! until the next time: a long sleep would not notice a suspend, a clock change or a
//! job added from the command line.

use async_trait::async_trait;
use cc_core::schedule::{Job, JobKind, Schedule};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

const TICK: Duration = Duration::from_secs(5);

/// What to do with things that are due.
#[async_trait]
pub trait Deliver: Send + Sync {
    /// `missed`: their time passed while the computer was off or asleep.
    async fn remind(&self, jobs: &[Job], missed: bool);
    async fn start(&self, job: &Job);
    /// A task whose time passed: offer it instead of running it.
    async fn missed_task(&self, job: &Job);
}

pub struct Runner {
    schedule: Arc<Schedule>,
    missed_after: SignedDuration,
    /// Handled in this run. Guards against repeats when the file cannot be written.
    handled: HashSet<(u32, Timestamp)>,
}

impl Runner {
    pub fn new(schedule: Arc<Schedule>, missed_after_minutes: u32) -> Self {
        Self {
            schedule,
            missed_after: SignedDuration::from_mins(i64::from(missed_after_minutes.max(1))),
            handled: HashSet::new(),
        }
    }

    fn finish(&mut self, job: &Job, now: &ZonedDateTime) {
        self.handled.insert((job.id, job.next));
        if let Err(e) = self.schedule.finish(job.id, now) {
            tracing::warn!("schedule: {e}");
        }
    }

    /// Deal with everything due at `now`.
    pub async fn tick(&mut self, now: &ZonedDateTime, to: &dyn Deliver) {
        let mut due = self.schedule.due(now.timestamp(), self.missed_after);
        due.retain(|d| !self.handled.contains(&(d.job.id, d.job.next)));
        let (reminders, tasks): (Vec<_>, Vec<_>) = due
            .into_iter()
            .partition(|d| d.job.kind == JobKind::Reminder);
        for d in tasks {
            // Crossed off first: a task must never run twice.
            self.finish(&d.job, now);
            if d.missed {
                to.missed_task(&d.job).await;
            } else {
                to.start(&d.job).await;
            }
        }
        for missed in [true, false] {
            let jobs: Vec<Job> = reminders
                .iter()
                .filter(|d| d.missed == missed)
                .map(|d| d.job.clone())
                .collect();
            if !jobs.is_empty() {
                // Crossed off last: a reminder must never get lost.
                to.remind(&jobs, missed).await;
                for j in &jobs {
                    self.finish(j, now);
                }
            }
        }
    }

    pub async fn run(mut self, to: Arc<dyn Deliver>) {
        loop {
            self.tick(&ZonedDateTime::now(), to.as_ref()).await;
            tokio::time::sleep(TICK).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::schedule::{NewJob, Repeat};
    use jiff::civil::{DateTime, time};
    use jiff::tz::TimeZone;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Log(Mutex<Vec<String>>);

    #[async_trait]
    impl Deliver for Log {
        async fn remind(&self, jobs: &[Job], missed: bool) {
            let texts: Vec<_> = jobs.iter().map(|j| j.text.as_str()).collect();
            let how = if missed { "late" } else { "now" };
            let line = format!("{how}: {}", texts.join("+"));
            self.0.lock().unwrap().push(line);
        }
        async fn start(&self, job: &Job) {
            self.0.lock().unwrap().push(format!("start: {}", job.text));
        }
        async fn missed_task(&self, job: &Job) {
            self.0.lock().unwrap().push(format!("offer: {}", job.text));
        }
    }

    impl Log {
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    fn at(t: &str) -> ZonedDateTime {
        t.parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::get("America/Denver").unwrap())
            .unwrap()
    }

    fn add(s: &Schedule, kind: JobKind, text: &str, when: &str) {
        let new = NewJob {
            kind,
            text: text.into(),
            title: String::new(),
            downloads: false,
            programs: false,
            at: Some(at(when).timestamp()),
            repeat: None,
        };
        s.add(new, &at("2026-12-17T06:00")).unwrap();
    }

    #[tokio::test]
    async fn on_time_then_never_again() {
        let dir = tempfile::tempdir().unwrap();
        let s = Arc::new(Schedule::open(dir.path().join("s.json")));
        add(&s, JobKind::Reminder, "call", "2026-12-17T15:00");
        add(&s, JobKind::Task, "news", "2026-12-17T15:00");
        let (mut r, log) = (Runner::new(s.clone(), 5), Log::default());
        r.tick(&at("2026-12-17T14:59"), &log).await;
        assert!(log.take().is_empty());
        r.tick(&at("2026-12-17T15:00"), &log).await;
        assert_eq!(log.take(), ["start: news", "now: call"]);
        r.tick(&at("2026-12-17T15:01"), &log).await;
        assert!(log.take().is_empty());
        assert!(s.jobs().is_empty());
    }

    #[tokio::test]
    async fn after_a_long_sleep_reminders_come_together_and_tasks_are_offered() {
        let dir = tempfile::tempdir().unwrap();
        let s = Arc::new(Schedule::open(dir.path().join("s.json")));
        add(&s, JobKind::Reminder, "call", "2026-12-17T09:00");
        add(&s, JobKind::Reminder, "stretch", "2026-12-17T10:00");
        add(&s, JobKind::Reminder, "tea", "2026-12-17T14:58");
        let daily = NewJob {
            kind: JobKind::Task,
            text: "news".into(),
            title: String::new(),
            downloads: false,
            programs: false,
            at: None,
            repeat: Some(Repeat::Weekly {
                days: vec![],
                time: time(8, 0, 0, 0),
            }),
        };
        s.add(daily, &at("2026-12-14T12:00")).unwrap();
        let (mut r, log) = (Runner::new(s.clone(), 5), Log::default());
        r.tick(&at("2026-12-17T15:00"), &log).await;
        assert_eq!(
            log.take(),
            ["offer: news", "late: call+stretch", "now: tea"]
        );
        assert_eq!(s.jobs().len(), 1, "the daily task goes on");
        r.tick(&at("2026-12-18T08:00"), &log).await;
        assert_eq!(log.take(), ["start: news"]);
    }

    #[tokio::test]
    async fn a_broken_file_does_not_repeat_things() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.json");
        let s = Arc::new(Schedule::open(&path));
        add(&s, JobKind::Reminder, "call", "2026-12-17T15:00");
        std::fs::write(&path, "{oops").unwrap();
        let (mut r, log) = (Runner::new(s, 5), Log::default());
        r.tick(&at("2026-12-17T15:00"), &log).await;
        r.tick(&at("2026-12-17T15:01"), &log).await;
        assert_eq!(log.take(), ["now: call"]);
    }
}
