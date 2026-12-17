//! Times in words, for speech and for the model.

use super::job::{Repeat, Weekday};
use jiff::civil::Time;
use jiff::{Timestamp, ZonedDateTime};

/// "Thursday 2026-12-17 14:05 (America/Denver)"
pub fn now_line(now: &ZonedDateTime) -> String {
    format!(
        "{} ({})",
        now.strftime("%A %Y-%m-%d %H:%M"),
        now.time_zone().iana_name().unwrap_or("local time")
    )
}

/// "3 PM", "8:05 AM"
pub fn clock(t: Time) -> String {
    let (h, m) = (t.hour(), t.minute());
    let half = if h < 12 { "AM" } else { "PM" };
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    if m == 0 {
        format!("{h12} {half}")
    } else {
        format!("{h12}:{m:02} {half}")
    }
}

fn list(days: &[Weekday]) -> String {
    let names: Vec<&str> = days.iter().map(|d| d.name()).collect();
    match names.as_slice() {
        [] => "day".into(),
        [one] => (*one).into(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// When something is due: "today at 3 PM", "every weekday at 8 AM".
pub fn when(next: Timestamp, repeat: Option<&Repeat>, now: &ZonedDateTime) -> String {
    match repeat {
        Some(Repeat::Minutes(m)) if m % 60 == 0 => match m / 60 {
            1 => "every hour".into(),
            h => format!("every {h} hours"),
        },
        Some(Repeat::Minutes(m)) => format!("every {m} minutes"),
        Some(Repeat::Monthly { day, time }) => {
            format!("on day {day} of every month at {}", clock(*time))
        }
        Some(Repeat::Weekly { days, time }) => {
            let workdays = days.len() == 5 && Weekday::ALL[..5].iter().all(|d| days.contains(d));
            let which = if workdays {
                "weekday".into()
            } else if days.len() == 7 {
                "day".into()
            } else {
                list(days)
            };
            format!("every {which} at {}", clock(*time))
        }
        None => {
            let t = next.to_zoned_datetime(now.time_zone().clone());
            let at = clock(t.time());
            let days = now
                .date()
                .until(t.date())
                .map(|s| s.get_days())
                .unwrap_or(0);
            match days {
                0 => format!("today at {at}"),
                1 => format!("tomorrow at {at}"),
                2..7 => format!(
                    "on {} at {at}",
                    Weekday::ALL[t.date().weekday().to_monday_zero_offset() as usize].name()
                ),
                _ => format!("on {} at {at}", t.strftime("%B %-d, %Y")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{DateTime, time};
    use jiff::tz::TimeZone;

    fn at(t: &str) -> ZonedDateTime {
        t.parse::<DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::get("America/Denver").unwrap())
            .unwrap()
    }

    #[test]
    fn says_when() {
        let now = at("2026-12-17T14:05");
        assert_eq!(now_line(&now), "Thursday 2026-12-17 14:05 (America/Denver)");
        let one = |t: &str| when(at(t).timestamp(), None, &now);
        assert_eq!(one("2026-12-17T15:00"), "today at 3 PM");
        assert_eq!(one("2026-12-18T00:30"), "tomorrow at 12:30 AM");
        assert_eq!(one("2026-12-21T12:00"), "on Monday at 12 PM");
        assert_eq!(one("2027-01-05T09:00"), "on January 5, 2027 at 9 AM");
        let every = |r: Repeat| when(now.timestamp(), Some(&r), &now);
        let time = time(8, 0, 0, 0);
        let days = Weekday::ALL[..5].to_vec();
        assert_eq!(
            every(Repeat::Weekly { days, time }),
            "every weekday at 8 AM"
        );
        let days = vec![];
        assert_eq!(every(Repeat::Weekly { days, time }), "every day at 8 AM");
        let days = vec![Weekday::Tue, Weekday::Sat];
        assert_eq!(
            every(Repeat::Weekly { days, time }),
            "every Tuesday and Saturday at 8 AM"
        );
        assert_eq!(every(Repeat::Minutes(120)), "every 2 hours");
    }
}
