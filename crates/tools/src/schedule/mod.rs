//! `schedule`: reminders and background tasks for later.
//!
//! It is for a time the USER named. A task the model puts a moment from now
//! though he named none is a background task for now: it starts at once
//! ([`crate::background::start_now`]) when he asked for the background, else
//! it is refused (B3).
//!
//! What is said is a few words with the time ([`confirm`]); the whole text is
//! the message, for the panel and the model.

use async_trait::async_trait;
use cc_core::action::risk::Consent;
use cc_core::schedule::{Job, JobKind, NewJob, Repeat, Schedule, Weekday, when};
use cc_core::spoken::{MAX_WORDS, lower_first, naming};
use cc_core::traits::{Confirm, Tool, ToolOutput};
use cc_core::workers::{Asked, BackgroundDoor, Where};
use cc_core::{CoreError, Result};
use jiff::civil::{DateTime, Time};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use serde::Deserialize;
use std::sync::Arc;

pub struct ScheduleTool {
    pub schedule: Arc<Schedule>,
    /// Background tasks can run here (there is a back desk).
    pub tasks: bool,
    /// Where a task for now goes.
    pub door: BackgroundDoor,
}

/// A task this close, with no time named by him, is for now.
const NOW: SignedDuration = SignedDuration::from_mins(5);

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Args {
    op: String,
    kind: Option<JobKind>,
    text: String,
    title: String,
    at: Option<String>,
    in_minutes: Option<f64>,
    repeat: Option<RepeatArgs>,
    id: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RepeatArgs {
    days: Vec<Weekday>,
    day_of_month: Option<i8>,
    time: Option<String>,
    every_minutes: Option<u32>,
}

fn bad(why: impl Into<String>) -> CoreError {
    CoreError::tool("schedule", why)
}

fn repeat(r: RepeatArgs) -> Result<Repeat> {
    if let Some(m) = r.every_minutes {
        return Ok(Repeat::Minutes(m));
    }
    let time = r
        .time
        .ok_or_else(|| bad("repeat needs a time like \"08:00\", or every_minutes"))?;
    let time: Time = time
        .parse()
        .map_err(|_| bad(format!("`{time}` is not a time like \"08:00\"")))?;
    Ok(match r.day_of_month {
        Some(day) => Repeat::Monthly { day, time },
        None => Repeat::Weekly { days: r.days, time },
    })
}

/// The first time asked for, in the user's time zone.
fn first(at: Option<&str>, minutes: Option<f64>, now: &ZonedDateTime) -> Result<Option<Timestamp>> {
    if let Some(m) = minutes {
        if !(m > 0.0 && m < 5_300_000.0) {
            return Err(bad("in_minutes must be more than 0"));
        }
        let wait = SignedDuration::from_secs((m * 60.0).round() as i64);
        return now
            .timestamp()
            .checked_add(wait)
            .map(Some)
            .map_err(|e| bad(e.to_string()));
    }
    let Some(at) = at else { return Ok(None) };
    let t: DateTime = at.parse().map_err(|_| {
        bad(format!(
            "`{at}` is not a local time like \"2026-01-31T15:00\""
        ))
    })?;
    t.to_zoned_datetime(now.time_zone().clone())
        .map(|z| Some(z.timestamp()))
        .map_err(|e| bad(e.to_string()))
}

/// Whether the first time asked for is now, give or take [`NOW`].
fn is_now(a: &Args, now: &ZonedDateTime) -> bool {
    if a.repeat.is_some() {
        return false;
    }
    if let Some(m) = a.in_minutes {
        return m * 60.0 <= NOW.as_secs_f64();
    }
    a.at.as_deref()
        .and_then(|at| at.parse::<DateTime>().ok())
        .and_then(|t| t.to_zoned_datetime(now.time_zone().clone()).ok())
        .is_some_and(|t| t.timestamp().duration_since(now.timestamp()).abs() <= NOW)
}

/// How the message about a new task begins ([`sets_task`]).
const TASK_SET: &str = "I'll do this ";

/// Whether the tool's `message` says that a task was scheduled: its whole
/// text then goes on a card, since only a few words of it are said.
pub fn sets_task(message: &str) -> bool {
    message.starts_with(TASK_SET)
}

/// "`before` NAME `after`.", or `without` when the job's name does not fit or
/// a part of it could mislead.
fn say(job: &Job, before: &str, after: &str, without: String) -> String {
    let used = before.split_whitespace().count() + after.split_whitespace().count();
    MAX_WORDS
        .checked_sub(used)
        .and_then(|room| job.spoken_name(room))
        .map(|name| match job.kind {
            JobKind::Task => lower_first(&name),
            JobKind::Reminder => name,
        })
        .and_then(|name| naming(before, &name, after))
        .unwrap_or(without)
}

/// What is said about a new job: one short sentence with its time.
fn confirm(job: &Job, when: &str) -> String {
    match job.kind {
        JobKind::Reminder => {
            let plain = format!("Okay, I'll remind you {when}");
            say(job, &format!("{plain}:"), "", format!("{plain}."))
        }
        JobKind::Task => say(
            job,
            "Okay, I'll",
            when,
            format!("Okay, I'll do that {when}."),
        ),
    }
}

fn plain(message: String) -> ToolOutput {
    ToolOutput {
        message,
        ..Default::default()
    }
}

impl ScheduleTool {
    /// The tool's message at a given time, without his words (for tests).
    pub fn run_at(&self, args: serde_json::Value, now: &ZonedDateTime) -> Result<String> {
        self.run_for_at(args, &Asked::default(), now)
            .map(|out| out.message)
    }

    /// The tool at a given time.
    pub fn run_for_at(
        &self,
        args: serde_json::Value,
        asked: &Asked,
        now: &ZonedDateTime,
    ) -> Result<ToolOutput> {
        let a: Args = serde_json::from_value(args).map_err(|e| bad(e.to_string()))?;
        match a.op.as_str() {
            "add" => {
                let kind = a.kind.unwrap_or(JobKind::Reminder);
                if kind == JobKind::Task
                    && asked.is_known()
                    && !asked.names_a_time()
                    && is_now(&a, now)
                {
                    if asked.wants_background()
                        || self.door.chooses() && asked.place() == Where::Open
                    {
                        return crate::background::start_now(&self.door, &a.text, &a.title, asked);
                    }
                    return Err(bad(
                        "the user named no time, so nothing is scheduled: do it now yourself, \
                         or ask when they want it",
                    ));
                }
                if kind == JobKind::Task && !self.tasks {
                    return Err(bad(
                        "background tasks are off, so only reminders can be scheduled \
                         (tasks need background.enabled, screen_context and allow_actions)",
                    ));
                }
                let at = first(a.at.as_deref(), a.in_minutes, now)?;
                let repeat = a.repeat.map(repeat).transpose()?;
                let consent = match kind {
                    JobKind::Task => asked.consent(),
                    JobKind::Reminder => Consent::NONE,
                };
                let job = self.schedule.add(
                    NewJob {
                        kind,
                        text: a.text,
                        title: a.title,
                        at,
                        repeat,
                        downloads: consent.download,
                        programs: consent.program,
                    },
                    now,
                )?;
                let when = when(job.next, job.repeat.as_ref(), now);
                let message = match kind {
                    JobKind::Reminder => format!("I'll remind you {when}: {}", job.text),
                    JobKind::Task => format!("{TASK_SET}{when}: {}", job.text),
                };
                Ok(ToolOutput {
                    confirm: Confirm::Say(confirm(&job, &when)),
                    ..plain(message)
                })
            }
            "list" => Ok(plain(list(&self.schedule, now))),
            "cancel" => {
                let id =
                    a.id.ok_or_else(|| bad("cancel needs the id; list shows them"))?;
                match self.schedule.cancel(id)? {
                    Some(job) => Ok(ToolOutput {
                        confirm: Confirm::Say(say(
                            &job,
                            "Okay, cancelled:",
                            "",
                            "Okay, I cancelled that.".into(),
                        )),
                        ..plain(format!("Cancelled: {}", job.text))
                    }),
                    None => Err(bad(format!("nothing is scheduled with id {id}"))),
                }
            }
            other => Err(bad(format!("unknown op `{other}` (add, list, cancel)"))),
        }
    }
}

/// Every job on a line, with its id.
pub fn list(schedule: &Schedule, now: &ZonedDateTime) -> String {
    let jobs = schedule.jobs();
    if jobs.is_empty() {
        return "Nothing is scheduled.".into();
    }
    jobs.iter()
        .map(|j| {
            let kind = match j.kind {
                JobKind::Reminder => "reminder",
                JobKind::Task => "task",
            };
            let when = when(j.next, j.repeat.as_ref(), now);
            if j.title.is_empty() {
                format!("{}. {kind} {when}: {}", j.id, j.text)
            } else {
                format!("{}. {kind} {when}: {} ({})", j.id, j.title, j.text)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[async_trait]
impl Tool for ScheduleTool {
    fn name(&self) -> &'static str {
        "schedule"
    }
    fn usage(&self) -> &'static str {
        r#"set a reminder, or a task to run later in the background on a hidden desktop, only for a time the user named, never for now. Work out times from "Now". args: {"op":"add","kind":"reminder"|"task","text":"Call the dentist","title":"call the dentist","at":"2026-01-31T15:00" or "in_minutes":20,"repeat":{"days":["mon","tue"],"time":"08:00"} (no days = every day) or {"day_of_month":1,"time":"09:00"} or {"every_minutes":60}} | {"op":"list"} | {"op":"cancel","id":3}. Write a task's text as a full request that makes sense on its own, and its title in two to six of the same words, starting with a verb ("download FreeBSD"). The app tells the user what was set or cancelled, so leave "say" out, and after an add or cancel finish with an empty done message unless there is more to do. Ask when the time is unclear."#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        self.run_for(args, &Asked::default()).await
    }
    async fn run_for(&self, args: serde_json::Value, asked: &Asked) -> Result<ToolOutput> {
        self.run_for_at(args, asked, &ZonedDateTime::now())
    }
}

#[cfg(test)]
mod tests;
