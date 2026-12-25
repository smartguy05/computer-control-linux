//! One scheduled thing and when it comes round again.

use jiff::civil::{Date, Time};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobKind {
    /// Said aloud and shown on a card.
    Reminder,
    /// Runs on the back desk like "in the background, …".
    Task,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Weekday {
    pub const ALL: [Self; 7] = [
        Self::Mon,
        Self::Tue,
        Self::Wed,
        Self::Thu,
        Self::Fri,
        Self::Sat,
        Self::Sun,
    ];

    fn of(date: Date) -> Self {
        Self::ALL[date.weekday().to_monday_zero_offset() as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Mon => "Monday",
            Self::Tue => "Tuesday",
            Self::Wed => "Wednesday",
            Self::Thu => "Thursday",
            Self::Fri => "Friday",
            Self::Sat => "Saturday",
            Self::Sun => "Sunday",
        }
    }
}

/// How a job repeats. Times of day are local, whatever the clocks do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    /// At `time` on `days` (empty = every day).
    Weekly { days: Vec<Weekday>, time: Time },
    /// At `time` on `day`, or on the last day of shorter months.
    Monthly { day: i8, time: Time },
    /// Every so many minutes.
    Minutes(u32),
}

impl Repeat {
    /// The first time after `now`.
    pub fn next_after(&self, now: &ZonedDateTime) -> Option<Timestamp> {
        let at = |date: Date, time: Time| -> Option<Timestamp> {
            // A time the clocks skip moves forward; one they repeat happens once.
            let t = date
                .to_datetime(time)
                .to_zoned_datetime(now.time_zone().clone())
                .ok()?
                .timestamp();
            (t > now.timestamp()).then_some(t)
        };
        match self {
            Self::Minutes(m) => now
                .timestamp()
                .checked_add(SignedDuration::from_mins(i64::from((*m).max(1))))
                .ok(),
            Self::Weekly { days, time } => {
                let mut date = now.date();
                for _ in 0..=8 {
                    if (days.is_empty() || days.contains(&Weekday::of(date)))
                        && let Some(t) = at(date, *time)
                    {
                        return Some(t);
                    }
                    date = date.tomorrow().ok()?;
                }
                None
            }
            Self::Monthly { day, time } => {
                let mut first = now.date().first_of_month();
                for _ in 0..3 {
                    let day = (*day).clamp(1, first.days_in_month());
                    let date = first.with().day(day).build().ok()?;
                    if let Some(t) = at(date, *time) {
                        return Some(t);
                    }
                    first = first.last_of_month().tomorrow().ok()?;
                }
                None
            }
        }
    }
}

/// Something scheduled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: u32,
    pub kind: JobKind,
    /// What to say, or what to do.
    pub text: String,
    /// A few words for it ("download FreeBSD"), when it has its own; see
    /// [`name`](Self::name).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub next: Timestamp,
    /// His own words asked for a download when he scheduled it. The text is the
    /// model's, so it never says so itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub downloads: bool,
    /// The download he asked for is a program's
    /// ([`Consent::program`](crate::action::risk::Consent)).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub programs: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
}

impl Job {
    /// What it is called wherever it is said or shown short: its title, else
    /// a few words of its text ([`title`](super::title)). The whole `text` is
    /// for the card and the panel.
    pub fn name(&self) -> String {
        super::title::name(&self.title, &self.text, crate::spoken::TITLE_WORDS)
    }

    /// The same in at most `max` words, to be said. A reminder's words are
    /// what he asked to hear: `None` when they would have to be cut into
    /// something else.
    pub fn spoken_name(&self, max: usize) -> Option<String> {
        match self.kind {
            JobKind::Reminder => crate::spoken::fact(&self.text, max),
            JobKind::Task => {
                Some(super::title::name(&self.title, &self.text, max)).filter(|n| !n.is_empty())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{DateTime, time};
    use jiff::tz::TimeZone;

    fn denver(t: &str) -> ZonedDateTime {
        t.parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::get("America/Denver").unwrap())
            .unwrap()
    }

    fn next(r: &Repeat, now: &str) -> String {
        let now = denver(now);
        r.next_after(&now)
            .unwrap()
            .to_zoned_datetime(now.time_zone().clone())
            .datetime()
            .to_string()
    }

    #[test]
    fn weekdays_skip_the_weekend() {
        use Weekday::*;
        let r = Repeat::Weekly {
            days: vec![Mon, Tue, Wed, Thu, Fri],
            time: time(8, 0, 0, 0),
        };
        // 2026-12-17 is a Thursday.
        assert_eq!(next(&r, "2026-12-17T07:59"), "2026-12-17T08:00:00");
        assert_eq!(next(&r, "2026-12-17T08:00"), "2026-12-18T08:00:00");
        assert_eq!(next(&r, "2026-12-18T09:00"), "2026-12-21T08:00:00");
        let one = Repeat::Weekly {
            days: vec![Thu],
            time: time(8, 0, 0, 0),
        };
        assert_eq!(next(&one, "2026-12-17T08:00"), "2026-12-24T08:00:00");
    }

    #[test]
    fn local_time_holds_when_the_clocks_change() {
        let daily = |h, m| Repeat::Weekly {
            days: vec![],
            time: time(h, m, 0, 0),
        };
        // US clocks go forward on 2027-03-14 and back on 2027-11-07.
        assert_eq!(
            next(&daily(8, 0), "2027-03-13T09:00"),
            "2027-03-14T08:00:00"
        );
        assert_eq!(
            next(&daily(8, 0), "2027-11-06T09:00"),
            "2027-11-07T08:00:00"
        );
        // 2:30 does not exist that night: half an hour after the jump instead.
        assert_eq!(
            next(&daily(2, 30), "2027-03-13T09:00"),
            "2027-03-14T03:30:00"
        );
        // 1:30 happens twice in November, but is due once.
        let now = denver("2027-11-06T09:00");
        let first = daily(1, 30).next_after(&now).unwrap();
        let after = first.to_zoned_datetime(now.time_zone().clone());
        let second = daily(1, 30).next_after(&after).unwrap();
        assert_eq!(second.duration_since(first).as_hours(), 25);
    }

    #[test]
    fn the_31st_becomes_the_last_day() {
        let r = Repeat::Monthly {
            day: 31,
            time: time(9, 0, 0, 0),
        };
        assert_eq!(next(&r, "2027-01-31T10:00"), "2027-02-28T09:00:00");
        assert_eq!(next(&r, "2027-02-28T09:00"), "2027-03-31T09:00:00");
        assert_eq!(next(&r, "2026-12-31T09:30"), "2027-01-31T09:00:00");
    }

    #[test]
    fn minutes() {
        assert_eq!(
            next(&Repeat::Minutes(90), "2026-12-17T23:00"),
            "2026-12-18T00:30:00"
        );
    }
}
