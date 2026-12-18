//! `schedule`: reminders and background tasks for later.

use async_trait::async_trait;
use cc_core::schedule::{JobKind, NewJob, Repeat, Schedule, Weekday, when};
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};
use jiff::civil::{DateTime, Time};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use serde::Deserialize;
use std::sync::Arc;

pub struct ScheduleTool {
    pub schedule: Arc<Schedule>,
    /// Background tasks can run here (there is a back desk).
    pub tasks: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Args {
    op: String,
    kind: Option<JobKind>,
    text: String,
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

impl ScheduleTool {
    /// The tool at a given time (for tests).
    pub fn run_at(&self, args: serde_json::Value, now: &ZonedDateTime) -> Result<String> {
        let a: Args = serde_json::from_value(args).map_err(|e| bad(e.to_string()))?;
        match a.op.as_str() {
            "add" => {
                let kind = a.kind.unwrap_or(JobKind::Reminder);
                if kind == JobKind::Task && !self.tasks {
                    return Err(bad(
                        "background tasks are off, so only reminders can be scheduled \
                         (tasks need background.enabled, screen_context and allow_actions)",
                    ));
                }
                let at = first(a.at.as_deref(), a.in_minutes, now)?;
                let repeat = a.repeat.map(repeat).transpose()?;
                let job = self.schedule.add(
                    NewJob {
                        kind,
                        text: a.text,
                        at,
                        repeat,
                    },
                    now,
                )?;
                let when = when(job.next, job.repeat.as_ref(), now);
                Ok(match kind {
                    JobKind::Reminder => format!("I'll remind you {when}: {}", job.text),
                    JobKind::Task => format!("I'll do this {when}: {}", job.text),
                })
            }
            "list" => Ok(list(&self.schedule, now)),
            "cancel" => {
                let id =
                    a.id.ok_or_else(|| bad("cancel needs the id; list shows them"))?;
                match self.schedule.cancel(id)? {
                    Some(job) => Ok(format!("Cancelled: {}", job.text)),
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
            format!(
                "{}. {kind} {}: {}",
                j.id,
                when(j.next, j.repeat.as_ref(), now),
                j.text
            )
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
        r#"set a reminder, or a task to run later in the background on a hidden desktop, only when the user asks. Work out times from "Now". args: {"op":"add","kind":"reminder"|"task","text":"Call the dentist","at":"2026-01-31T15:00" or "in_minutes":20,"repeat":{"days":["mon","tue"],"time":"08:00"} (no days = every day) or {"day_of_month":1,"time":"09:00"} or {"every_minutes":60}} | {"op":"list"} | {"op":"cancel","id":3}. Write a task's text as a full request that makes sense on its own. The app tells the user the time it set, so after an add finish with an empty done message unless there is more to do. Ask when the time is unclear."#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        Ok(ToolOutput {
            message: self.run_at(args, &ZonedDateTime::now())?,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::TimeZone;
    use serde_json::json;

    fn tool(tasks: bool) -> (tempfile::TempDir, ScheduleTool, ZonedDateTime) {
        let dir = tempfile::tempdir().unwrap();
        let schedule = Arc::new(Schedule::open(dir.path().join("s.json")));
        let now = "2026-12-17T14:00"
            .parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::get("America/Denver").unwrap())
            .unwrap();
        (dir, ScheduleTool { schedule, tasks }, now)
    }

    #[test]
    fn adds_lists_and_cancels() {
        let (_d, t, now) = tool(true);
        let run = |a| t.run_at(a, &now);
        assert_eq!(
            run(json!({"op":"add","kind":"reminder","text":"call the dentist","at":"2026-12-17T15:00"}))
                .unwrap(),
            "I'll remind you today at 3 PM: call the dentist"
        );
        assert_eq!(
            run(json!({"op":"add","text":"stretch","in_minutes":20})).unwrap(),
            "I'll remind you today at 2:20 PM: stretch"
        );
        assert_eq!(
            run(
                json!({"op":"add","kind":"task","text":"Summarize the Linux news",
                "repeat":{"days":["mon","tue","wed","thu","fri"],"time":"08:00"}})
            )
            .unwrap(),
            "I'll do this every weekday at 8 AM: Summarize the Linux news"
        );
        assert_eq!(
            run(json!({"op":"list"})).unwrap().lines().next(),
            Some("2. reminder today at 2:20 PM: stretch")
        );
        assert!(
            run(json!({"op":"cancel","id":2}))
                .unwrap()
                .contains("stretch")
        );
        assert!(run(json!({"op":"cancel","id":2})).is_err());
    }

    #[test]
    fn explains_what_is_wrong() {
        let (_d, t, now) = tool(false);
        for (args, why) in [
            (
                json!({"op":"add","kind":"task","text":"x","in_minutes":5}),
                "background tasks are off",
            ),
            (
                json!({"op":"add","text":"x","at":"2026-12-17T13:00"}),
                "past",
            ),
            (
                json!({"op":"add","text":"x","at":"tomorrow"}),
                "not a local time",
            ),
            (
                json!({"op":"add","text":"x","repeat":{"days":["mon"]}}),
                "needs a time",
            ),
            (json!({"op":"add","text":"x"}), "needs a time"),
            (
                json!({"op":"add","text":"x","in_minutes":-3}),
                "more than 0",
            ),
            (json!({"op":"dance"}), "unknown op"),
        ] {
            let e = t.run_at(args.clone(), &now).unwrap_err().to_string();
            assert!(e.contains(why), "{args}: {e}");
        }
        assert!(t.schedule.jobs().is_empty());
    }
}
