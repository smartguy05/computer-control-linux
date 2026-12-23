//! The saved jobs, shared by the `schedule` tool, the runner and the CLI.

use super::job::{Job, JobKind, Repeat};
use crate::config::data_dir;
use crate::error::{CoreError, Result};
use crate::store_file::{Format, StoreFile};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Most jobs kept at once.
pub const MAX_JOBS: usize = 100;

/// Shortest repeat for a task (each run is several model calls) and a reminder.
const MIN_TASK_MINUTES: u32 = 15;
const MIN_REMINDER_MINUTES: u32 = 1;

/// Longest text of a job, in characters.
const MAX_TEXT: usize = 600;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Doc {
    /// Ids are not used again, so "cancel 3" cannot hit a newer job.
    #[serde(default)]
    last_id: u32,
    #[serde(default)]
    jobs: Vec<Job>,
}

/// A job to add.
#[derive(Debug, Clone, PartialEq)]
pub struct NewJob {
    pub kind: JobKind,
    pub text: String,
    /// A few words for it, or empty ([`checked_title`]).
    pub title: String,
    /// The first time. `None` works it out from `repeat`.
    pub at: Option<Timestamp>,
    pub repeat: Option<Repeat>,
}

/// A job whose time has come.
#[derive(Debug, Clone, PartialEq)]
pub struct Due {
    pub job: Job,
    /// Its time passed while the computer was off or asleep.
    pub missed: bool,
}

pub struct Schedule {
    file: StoreFile<Doc>,
}

fn refuse(why: &str) -> CoreError {
    CoreError::tool("schedule", why)
}

/// `title` when it honestly names `text`: at most a few sayable words, each
/// one that means something also in the text (so a task cannot be announced
/// as something else). Empty otherwise: then the text's own first words name
/// it ([`Job::name`]).
pub fn checked_title(title: &str, text: &str) -> String {
    const PLAIN: [&str; 8] = ["the", "and", "for", "with", "from", "your", "his", "her"];
    let words = |t: &str| -> Vec<String> {
        t.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() > 2 && !PLAIN.contains(w))
            .map(|w| w.chars().take(5).collect())
            .collect()
    };
    let title = crate::spoken::title(title, crate::spoken::TITLE_WORDS);
    let (named, has) = (words(&title), words(text));
    if !named.is_empty() && named.iter().all(|w| has.contains(w)) {
        title
    } else {
        String::new()
    }
}

impl Schedule {
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self {
            file: StoreFile::new(path, Format::Json),
        }
    }

    /// `~/.local/share/cclinux/memory/schedule.json`
    pub fn open_default() -> Result<Self> {
        Ok(Self::open(data_dir()?.join("memory/schedule.json")))
    }

    /// All jobs, soonest first.
    pub fn jobs(&self) -> Vec<Job> {
        let mut jobs = self.file.get().jobs;
        jobs.sort_by_key(|j| (j.next, j.id));
        jobs
    }

    pub fn take_problem(&self) -> Option<String> {
        self.file.take_problem()
    }

    pub fn add(&self, new: NewJob, now: &ZonedDateTime) -> Result<Job> {
        let text: String = new.text.trim().chars().take(MAX_TEXT).collect();
        if text.is_empty() {
            return Err(refuse("text is empty"));
        }
        let title = checked_title(&new.title, &text);
        if let Some(Repeat::Minutes(m)) = new.repeat {
            let min = match new.kind {
                JobKind::Task => MIN_TASK_MINUTES,
                JobKind::Reminder => MIN_REMINDER_MINUTES,
            };
            if m < min {
                return Err(refuse(&format!(
                    "it can repeat every {min} minutes at most"
                )));
            }
        }
        let next = match (new.at, &new.repeat) {
            (Some(t), _) if t > now.timestamp() => t,
            (Some(_), None) => return Err(refuse("that time is in the past")),
            (_, Some(r)) => r.next_after(now).ok_or_else(|| refuse("no such time"))?,
            (None, None) => return Err(refuse("it needs a time: at, in_minutes or repeat")),
        };
        self.file.update(|doc| {
            if doc.jobs.len() >= MAX_JOBS {
                return Err(refuse("too many things are scheduled; cancel some first"));
            }
            doc.last_id += 1;
            let job = Job {
                id: doc.last_id,
                kind: new.kind,
                text,
                title,
                next,
                repeat: new.repeat,
            };
            doc.jobs.push(job.clone());
            Ok(job)
        })?
    }

    /// Remove a job; returns it if it existed.
    pub fn cancel(&self, id: u32) -> Result<Option<Job>> {
        self.file.update(|doc| {
            let i = doc.jobs.iter().position(|j| j.id == id)?;
            Some(doc.jobs.remove(i))
        })
    }

    /// Jobs due at `now`, oldest first. They stay due until [`finish`](Self::finish).
    pub fn due(&self, now: Timestamp, missed_after: SignedDuration) -> Vec<Due> {
        self.jobs()
            .into_iter()
            .filter(|j| j.next <= now)
            .map(|job| Due {
                missed: now.duration_since(job.next) > missed_after,
                job,
            })
            .collect()
    }

    /// A due job has been dealt with: on to its next time, or gone. However many
    /// times it missed, it comes round once.
    pub fn finish(&self, id: u32, now: &ZonedDateTime) -> Result<()> {
        self.file.update(|doc| {
            let Some(i) = doc.jobs.iter().position(|j| j.id == id) else {
                return;
            };
            match doc.jobs[i].repeat.as_ref().and_then(|r| r.next_after(now)) {
                Some(next) => doc.jobs[i].next = next,
                None => {
                    doc.jobs.remove(i);
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::Weekday;
    use jiff::civil::{DateTime, time};
    use jiff::tz::TimeZone;

    fn at(t: &str) -> ZonedDateTime {
        t.parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::get("America/Denver").unwrap())
            .unwrap()
    }

    fn schedule() -> (tempfile::TempDir, Schedule) {
        let dir = tempfile::tempdir().unwrap();
        let s = Schedule::open(dir.path().join("schedule.json"));
        (dir, s)
    }

    fn once(text: &str, t: &str) -> NewJob {
        NewJob {
            kind: JobKind::Reminder,
            text: text.into(),
            title: String::new(),
            at: Some(at(t).timestamp()),
            repeat: None,
        }
    }

    const FIVE: SignedDuration = SignedDuration::from_mins(5);

    #[test]
    fn a_reminder_is_due_once_and_survives_a_restart() {
        let (dir, s) = schedule();
        let now = at("2026-12-17T14:00");
        s.add(once("call", "2026-12-17T15:00"), &now).unwrap();
        assert!(s.due(now.timestamp(), FIVE).is_empty());
        let three = at("2026-12-17T15:01");
        // Not finished: still due after a restart.
        let s = Schedule::open(dir.path().join("schedule.json"));
        let due = s.due(three.timestamp(), FIVE);
        assert_eq!(due.len(), 1);
        assert!(!due[0].missed);
        assert!(s.due(at("2026-12-17T18:00").timestamp(), FIVE)[0].missed);
        s.finish(due[0].job.id, &three).unwrap();
        assert!(s.jobs().is_empty());
        // Ids are not used again.
        let j = s.add(once("again", "2026-12-18T15:00"), &three).unwrap();
        assert_eq!(j.id, 2);
    }

    #[test]
    fn missed_repeats_collapse_to_one() {
        let (_dir, s) = schedule();
        let daily = NewJob {
            kind: JobKind::Task,
            text: "news".into(),
            title: String::new(),
            at: None,
            repeat: Some(Repeat::Weekly {
                days: Weekday::ALL[..5].to_vec(),
                time: time(8, 0, 0, 0),
            }),
        };
        s.add(daily, &at("2026-12-14T12:00")).unwrap();
        let thursday = at("2026-12-17T14:00");
        let due = s.due(thursday.timestamp(), FIVE);
        assert_eq!(due.len(), 1);
        assert!(due[0].missed);
        s.finish(due[0].job.id, &thursday).unwrap();
        assert_eq!(s.jobs()[0].next, at("2026-12-18T08:00").timestamp());
    }

    #[test]
    fn a_title_must_name_what_the_task_does() {
        let text =
            "Find the latest FreeBSD release on freebsd.org and download its ISO to ~/Downloads.";
        for (title, want) in [
            ("Download FreeBSD", "Download FreeBSD"),
            ("the FreeBSD download.", "the FreeBSD download"),
            // Something else, or nothing at all: the text names itself.
            ("Water the plants", ""),
            ("buy FreeBSD", ""),
            ("https://freebsd.org", ""),
            ("  ", ""),
        ] {
            assert_eq!(checked_title(title, text), want, "{title}");
        }
        let (_dir, s) = schedule();
        let now = at("2026-12-17T14:00");
        let mut new = once(text, "2026-12-17T15:00");
        new.title = "download FreeBSD".into();
        assert_eq!(s.add(new.clone(), &now).unwrap().name(), "download FreeBSD");
        new.title = "read your mail".into();
        let job = s.add(new, &now).unwrap();
        assert_eq!(job.name(), "Find the latest FreeBSD release on freebsd.org");
        assert_eq!(job.text, text, "the whole task stays");
    }

    #[test]
    fn a_schedule_from_before_titles_still_reads() {
        let job: Job = serde_json::from_str(
            r#"{"id":1,"kind":"reminder","text":"call Sam","next":"2026-12-17T15:00:00Z"}"#,
        )
        .unwrap();
        assert_eq!(job.name(), "call Sam");
    }

    #[test]
    fn refuses_the_past_and_floods() {
        let (_dir, s) = schedule();
        let now = at("2026-12-17T14:00");
        assert!(s.add(once("x", "2026-12-17T13:00"), &now).is_err());
        assert!(s.add(once("  ", "2026-12-17T15:00"), &now).is_err());
        let every = |kind, m| NewJob {
            kind,
            text: "x".into(),
            title: String::new(),
            at: None,
            repeat: Some(Repeat::Minutes(m)),
        };
        assert!(s.add(every(JobKind::Task, 5), &now).is_err());
        assert!(s.add(every(JobKind::Reminder, 5), &now).is_ok());
        let nothing = NewJob {
            repeat: None,
            ..every(JobKind::Task, 0)
        };
        assert!(s.add(nothing, &now).is_err());
        assert!(s.cancel(1).unwrap().is_some());
        assert!(s.cancel(1).unwrap().is_none());
    }
}
