//! Decide whether a request runs in the background.

use super::asked::opens_with_a_time;

/// Where a request should run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Queue on the primary assistant.
    Primary(String),
    /// Run beside the primary assistant: on the back desk when there is one, else
    /// on an extra assistant. The marker words have been removed.
    Background(String),
}

const PREFIXES: [&str; 6] = [
    "in the background",
    "background task",
    "meanwhile",
    "in parallel",
    "at the same time",
    "simultaneously",
];

const SEPARATORS: [char; 5] = [',', ' ', ':', '.', '…'];

/// Trailing markers ("find the cheapest flight in the background").
const SUFFIXES: [&str; 2] = ["in the background", "in the background please"];

fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    if !head.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let rest = &text[prefix.len()..];
    (rest.is_empty() || rest.starts_with(SEPARATORS)).then_some(rest)
}

fn strip_suffix_ci<'a>(text: &'a str, suffix: &str) -> Option<&'a str> {
    let start = text.len().checked_sub(suffix.len())?;
    let tail = text.get(start..)?;
    if !tail.eq_ignore_ascii_case(suffix) {
        return None;
    }
    let rest = &text[..start];
    rest.ends_with(SEPARATORS).then_some(rest)
}

/// Questions about the screen ("what is in the background?") are not tasks.
const QUESTION_WORDS: [&str; 10] = [
    "what", "who", "where", "why", "how", "is", "are", "does", "do", "can",
];

fn is_question(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or("");
    QUESTION_WORDS.iter().any(|w| first.eq_ignore_ascii_case(w))
}

/// "Every morning at eight, …", "in 20 minutes, …", "remind me …": something to
/// schedule, even if it mentions the background. Only the primary assistant can.
pub(super) fn is_for_later(text: &str) -> bool {
    const EVERY: [&str; 16] = [
        "day",
        "morning",
        "afternoon",
        "evening",
        "night",
        "weekday",
        "week",
        "month",
        "hour",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let clean: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = clean.split_whitespace().collect();
    let unit = |w: &str| matches!(w, "minute" | "minutes" | "min" | "mins" | "hour" | "hours");
    words.windows(2).any(|w| {
        w[0] == "every" && EVERY.contains(&w[1].trim_end_matches('s')) || w == ["remind", "me"]
    }) || words
        .windows(3)
        .any(|w| (w[0] == "in" || w[0] == "every") && unit(w[2]) || w == ["half", "an", "hour"])
}

/// Route a request by its leading (or trailing) words, case-insensitive.
pub fn route(request: &str) -> Route {
    let trimmed = request.trim();
    if is_for_later(trimmed) {
        return Route::Primary(trimmed.to_string());
    }
    for prefix in PREFIXES {
        if let Some(rest) = strip_prefix_ci(trimmed, prefix) {
            if opens_with_a_time(rest) {
                break;
            }
            return Route::Background(rest.trim_start_matches(SEPARATORS).to_string());
        }
    }
    let unpunctuated = trimmed.trim_end_matches(['.', '!', '?', ' ']);
    for suffix in SUFFIXES {
        if let Some(rest) = strip_suffix_ci(unpunctuated, suffix)
            && !is_question(rest)
            && !opens_with_a_time(rest)
        {
            return Route::Background(rest.trim_end_matches(SEPARATORS).to_string());
        }
    }
    Route::Primary(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_by_prefix() {
        assert_eq!(
            route("Meanwhile, draw a clock"),
            Route::Background("draw a clock".into())
        );
        assert_eq!(
            route("in parallel: open files"),
            Route::Background("open files".into())
        );
        assert_eq!(
            route("In the background, find today's top Linux story"),
            Route::Background("find today's top Linux story".into())
        );
        assert_eq!(route("meanwhilefoo"), Route::Primary("meanwhilefoo".into()));
        assert_eq!(
            route("  what time is it "),
            Route::Primary("what time is it".into())
        );
    }

    #[test]
    fn requests_for_later_go_to_the_assistant_that_can_schedule() {
        for r in [
            "Every weekday at 8, summarize the Linux news in the background",
            "in the background, check the build every hour",
            "in 20 minutes, look up flights in the background",
            "meanwhile remind me at three to call Sam",
            "Tomorrow, download the ISO in the background",
            "At 7:06 tonight download the ISO in the background.",
            "in the background, tonight at nine look up flights",
        ] {
            assert_eq!(route(r), Route::Primary(r.into()));
        }
        assert!(matches!(
            route("in the background, find every mention of GNOME"),
            Route::Background(_)
        ));
        // A time that is only what to look up.
        assert!(matches!(
            route("find flights for tomorrow in the background"),
            Route::Background(_)
        ));
    }

    #[test]
    fn routes_by_suffix() {
        assert_eq!(
            route("Find the cheapest flight to Denver in the background."),
            Route::Background("Find the cheapest flight to Denver".into())
        );
        assert_eq!(
            route("look up reviews, in the background please"),
            Route::Background("look up reviews".into())
        );
        assert_eq!(
            route("what is in the background"),
            Route::Primary("what is in the background".into()),
            "a question about the screen is not a task"
        );
    }
}
