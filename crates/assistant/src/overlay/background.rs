//! Background work in words: the pill's chip and the panel's status line. The
//! pill's dot shows the same thing in its own look (the extension's
//! `look.js`: a "background" dot while the foreground rests).

/// The chip's words for `count` background tasks, one of them waiting for the
/// user's answer when `waiting`: "1 background task", "2 background tasks",
/// "1 background task needs you", "2 background tasks: one needs you"; empty
/// for none. The extension tells a waiting task by the "needs you" at the end
/// (`look.js` `needsAnswer`): change both together.
pub fn background_words(count: usize, waiting: bool) -> String {
    match (count, waiting) {
        (0, _) => String::new(),
        (1, false) => "1 background task".into(),
        (1, true) => "1 background task needs you".into(),
        (n, false) => format!("{n} background tasks"),
        (n, true) => format!("{n} background tasks: one needs you"),
    }
}

/// The panel's status line for the same: "Working on 1 task in the
/// background." or "A background task needs your answer."; `None` for none
/// (the line is cleared, never left saying a task runs). The pill's caption
/// (`look.js`) uses the same words, without the full stop.
pub fn background_status(count: usize, waiting: bool) -> Option<String> {
    Some(match (count, waiting) {
        (0, _) => return None,
        (_, true) => "A background task needs your answer.".into(),
        (1, false) => "Working on 1 task in the background.".into(),
        (n, false) => format!("Working on {n} tasks in the background."),
    })
}

/// The panel's status line just after a Stop: "Stopped.", then what goes on in
/// the background ([`background_status`]).
pub fn stopped_status(count: usize, waiting: bool) -> String {
    match background_status(count, waiting) {
        Some(line) => format!("Stopped. {line}"),
        None => "Stopped.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_counts_tasks_and_says_when_one_needs_you() {
        assert_eq!(background_words(0, false), "");
        assert_eq!(background_words(1, false), "1 background task");
        assert_eq!(background_words(2, false), "2 background tasks");
        assert_eq!(background_words(1, true), "1 background task needs you");
        assert_eq!(
            background_words(2, true),
            "2 background tasks: one needs you"
        );
    }

    #[test]
    fn after_a_stop_the_panel_says_what_still_runs() {
        assert_eq!(stopped_status(0, false), "Stopped.");
        assert_eq!(
            stopped_status(1, false),
            "Stopped. Working on 1 task in the background."
        );
        assert_eq!(
            stopped_status(2, true),
            "Stopped. A background task needs your answer."
        );
    }

    #[test]
    fn the_panel_says_the_same_in_a_sentence() {
        assert_eq!(background_status(0, false), None);
        assert_eq!(background_status(0, true), None);
        assert_eq!(
            background_status(1, false).as_deref(),
            Some("Working on 1 task in the background.")
        );
        assert_eq!(
            background_status(3, false).as_deref(),
            Some("Working on 3 tasks in the background.")
        );
        assert_eq!(
            background_status(1, true).as_deref(),
            Some("A background task needs your answer.")
        );
    }
}
