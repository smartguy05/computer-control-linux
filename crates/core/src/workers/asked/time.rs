//! Whether words name a time.

use super::super::routing::is_for_later;
use super::{answer::REQUESTS, has, place, words};

const NUMBERS: [&str; 24] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "fifteen", "twenty", "thirty", "forty", "fifty", "sixty", "half", "quarter", "a",
    "an", "few", "couple",
];

fn is_number(w: &str) -> bool {
    NUMBERS.contains(&w) || w.parse::<u32>().is_ok()
}

/// "7:06", "7pm", "7" to "24", "706", "seven".
fn is_clock(w: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.len() <= 2 && s.chars().all(|c| c.is_ascii_digit());
    if let Some((h, m)) = w.split_once(':') {
        return digits(h) && digits(m);
    }
    if let Some(h) = w.strip_suffix("am").or_else(|| w.strip_suffix("pm")) {
        return digits(h);
    }
    match w.parse::<u32>() {
        Ok(n) => n <= 24 || (100..=2359).contains(&n) && n % 100 < 60,
        Err(_) => NUMBERS[..20].contains(&w),
    }
}

/// Whether `text` says to do it at once.
pub(super) fn says_now(text: &str) -> bool {
    let w = words(text);
    [
        "now",
        "right away",
        "straight away",
        "immediately",
        "as soon as",
    ]
    .iter()
    .any(|p| has(&w, p))
}

/// Whether `text`, which looks something up, says to do that later. A day in
/// it is what to look up ("the weather tomorrow"), and so is a bare number.
pub(super) fn puts_off(text: &str) -> bool {
    let w = words(text);
    let at = |i: usize| w.get(i).map_or("", String::as_str);
    let clock = |i: usize| {
        is_clock(at(i))
            && (at(i).ends_with(['m', 'M'])
                || at(i).contains(':')
                || matches!(
                    at(i + 1),
                    "" | "am" | "pm" | "o'clock" | "today" | "tonight" | "tomorrow"
                ))
    };
    is_for_later(text)
        || matches!(
            w.last().map(String::as_str),
            Some("later" | "shortly" | "soon")
        )
        || ["in a bit", "in a while", "in a little while", "in a moment"]
            .iter()
            .any(|p| has(&w, p))
        || (1..w.len()).any(|i| matches!(at(i - 1), "at" | "around" | "by") && clock(i))
}

/// Days and times a fetch can wait for.
const WHEN: [&str; 16] = [
    "tomorrow",
    "tonight",
    "noon",
    "midnight",
    "weekend",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "daily",
    "weekly",
    "hourly",
    "monthly",
];
/// What may follow a time that says when; a noun does not ("the Monday
/// crossword").
const AFTER_WHEN: [&str; 21] = [
    "", "and", "then", "or", "so", "at", "in", "on", "around", "by", "before", "after", "please",
    "thanks", "if", "when", "from", "with", "to", "for", "using",
];
/// Before a time that says which ("the crossword from Monday").
const WHICH: [&str; 5] = ["for", "from", "of", "since", "about"];

/// Whether `text`, which fetches something, says when to: a time in it may
/// also describe what to fetch ("a ten minute meditation").
pub(super) fn says_when(text: &str) -> bool {
    puts_off(text) || place::clauses(text).iter().any(|c| clause_says_when(c))
}

fn clause_says_when(w: &[String]) -> bool {
    let at = |i: usize| w.get(i).map_or("", String::as_str);
    let part = |i: usize| matches!(at(i), "morning" | "afternoon" | "evening" | "night");
    let unit = |i: usize| {
        let one = at(i).strip_suffix('s').unwrap_or(at(i));
        matches!(
            one,
            "second" | "minute" | "min" | "moment" | "hour" | "while" | "bit"
        )
    };
    // `i`: where the time begins, after its "this", "the" or "next"; `end`:
    // the word after it.
    let when = |i: usize, end: usize| {
        let mut b = i;
        while b > 0 && matches!(at(b - 1), "on" | "this" | "next" | "the" | "in" | "over") {
            b -= 1;
        }
        let which = b > 0 && WHICH.contains(&at(b - 1));
        let begins = b == 0 && REQUESTS.contains(&at(end));
        !which && (begins || AFTER_WHEN.contains(&at(end)))
    };
    (0..w.len()).any(|i| {
        let before = i.checked_sub(1).map_or("", at);
        if WHEN.contains(&at(i)) {
            return when(i, if part(i + 1) { i + 2 } else { i + 1 });
        }
        if part(i) {
            return matches!(before, "this" | "the" | "at") && when(i, i + 1);
        }
        if before == "next" && matches!(at(i), "week" | "month" | "year") {
            return when(i, i + 1);
        }
        // "Wait two minutes", "after an hour", "ten minutes from now".
        let waits = w[i.saturating_sub(4)..i]
            .iter()
            .any(|p| matches!(p.as_str(), "wait" | "give" | "after" | "within"));
        unit(i) && (waits || at(i + 1) == "later" || at(i + 1) == "from" && at(i + 2) == "now")
    })
}

/// Whether `text` names a time or a delay, or asks to schedule or remind. In
/// doubt it does: then a schedule goes on as asked.
pub(super) fn names_a_time(text: &str) -> bool {
    if is_for_later(text) {
        return true;
    }
    // "As soon as you can" is now.
    let text = text.to_lowercase().replace("as soon as", " ");
    let w = words(&text);
    let at = |i: usize| w.get(i).map_or("", String::as_str);
    let before = |i: usize, n: usize| w[i.saturating_sub(n)..i].iter().map(String::as_str);
    w.iter().enumerate().any(|(i, word)| {
        let single = word.strip_suffix('s').unwrap_or(word);
        match word.as_str() {
            "tomorrow" | "tonight" | "noon" | "midnight" | "later" | "soon" | "shortly"
            | "daily" | "weekly" | "hourly" | "monthly" | "o'clock" | "schedule" | "scheduled"
            | "remind" | "reminder" | "alarm" | "timer" => return true,
            "am" | "pm" => return i > 0 && is_clock(at(i - 1)),
            _ => {}
        }
        if word.contains(':') || word.ends_with("am") || word.ends_with("pm") {
            return is_clock(word);
        }
        match single {
            "weekday" | "weekend" | "monday" | "tuesday" | "wednesday" | "thursday" | "friday"
            | "saturday" | "sunday" => true,
            "morning" | "afternoon" | "evening" | "night" => before(i, 1)
                .any(|p| matches!(p, "this" | "the" | "every" | "each" | "in" | "tomorrow")),
            // "in two minutes", "wait two minutes", "every day", "a minute from now"
            "second" | "minute" | "min" | "moment" | "hour" | "day" | "week" | "month" | "bit"
            | "while" => {
                let delays = before(i, 4).any(|p| {
                    matches!(
                        p,
                        "in" | "after" | "every" | "each" | "next" | "within" | "wait" | "give"
                    )
                });
                let counted = before(i, 1).any(|p| {
                    is_number(p) || matches!(p, "of" | "little" | "every" | "each" | "next")
                });
                // "five minutes" and "an hour" by themselves too; "a second"
                // may be another one, "a day" how often.
                let alone = before(i, 1).any(|p| match p {
                    "a" | "an" => matches!(single, "minute" | "min" | "hour" | "while" | "moment"),
                    // Not "64-bit".
                    p => single != "bit" && is_number(p),
                });
                delays && counted || alone || matches!(at(i + 1), "from" | "later")
            }
            _ => {
                is_clock(word)
                    && before(i, 1).any(|p| {
                        matches!(
                            p,
                            "at" | "by" | "around" | "until" | "till" | "past" | "before" | "after"
                        )
                    })
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_is_told_from_a_minute_from_now() {
        for now in ["do it now", "right away please", "as soon as you can"] {
            assert!(says_now(now) && !names_a_time(now), "{now}");
        }
        assert!(names_a_time("a minute from now"));
        assert!(!says_now("I know"));
    }
}
