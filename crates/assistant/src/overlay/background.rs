//! Background work in words: the pill's chip and the panel's status line. The
//! pill's dot shows the same thing in its own look (the extension's
//! `look.js`: a "background" dot while the foreground rests).

/// The chip's words for `count` background tasks, one of them waiting for the
/// user's answer when `waiting`: "1 background task", "2 background tasks",
/// "1 background task needs you", "2 background tasks: one needs you"; empty
/// for none.
pub fn background_words(count: usize, waiting: bool) -> String {
    let _ = (count, waiting);
    String::new()
}

/// The panel's status line for the same: "Working on 1 task in the
/// background." or "A background task needs your answer."; `None` for none
/// (the line is cleared, never left saying a task runs).
pub fn background_status(count: usize, waiting: bool) -> Option<String> {
    let _ = (count, waiting);
    None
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
