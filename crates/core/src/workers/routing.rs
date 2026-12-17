//! Decide whether a request runs in the background.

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

/// Route a request by its leading (or trailing) words, case-insensitive.
pub fn route(request: &str) -> Route {
    let trimmed = request.trim();
    for prefix in PREFIXES {
        if let Some(rest) = strip_prefix_ci(trimmed, prefix) {
            return Route::Background(rest.trim_start_matches(SEPARATORS).to_string());
        }
    }
    let unpunctuated = trimmed.trim_end_matches(['.', '!', '?', ' ']);
    for suffix in SUFFIXES {
        if let Some(rest) = strip_suffix_ci(unpunctuated, suffix)
            && !is_question(rest)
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
