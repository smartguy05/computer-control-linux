//! Decide whether a request runs in parallel.

/// Where a request should run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Queue on the primary assistant.
    Primary(String),
    /// Run on an extra assistant; the prefix has been removed.
    Parallel(String),
}

const PREFIXES: [&str; 4] = [
    "meanwhile",
    "in parallel",
    "at the same time",
    "simultaneously",
];

/// Route a request by its leading words (case-insensitive).
pub fn route(request: &str) -> Route {
    let trimmed = request.trim();
    for prefix in PREFIXES {
        let Some(head) = trimmed.get(..prefix.len()) else {
            continue;
        };
        if !head.eq_ignore_ascii_case(prefix) {
            continue;
        }
        let rest = &trimmed[prefix.len()..];
        if rest.is_empty() || rest.starts_with([',', ' ', ':', '.', '…']) {
            return Route::Parallel(
                rest.trim_start_matches([',', ' ', ':', '.', '…'])
                    .to_string(),
            );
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
            Route::Parallel("draw a clock".into())
        );
        assert_eq!(
            route("in parallel: open files"),
            Route::Parallel("open files".into())
        );
        assert_eq!(route("meanwhilefoo"), Route::Primary("meanwhilefoo".into()));
        assert_eq!(
            route("  what time is it "),
            Route::Primary("what time is it".into())
        );
    }
}
