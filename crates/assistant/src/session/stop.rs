//! What one Stop ended, for its one line in the log: fixed words only, never
//! his words or anything on the screen.

use crate::StopSource;

/// What a Stop ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ended {
    /// A line being said, or waiting to be.
    pub speech: bool,
    /// Any listening but for the wake word: a recording, its transcription or
    /// the checks after it, an open follow-up or carry-on window.
    pub listening: bool,
    /// A foreground turn, running or queued.
    pub turn: bool,
    /// A foreground step waiting on its card.
    pub cards: bool,
    /// A background task the assistant chose by itself.
    pub background: bool,
}

/// The log line: "stop (shortcut): ended speech, listening", in the order of
/// [`Ended`]'s fields, or "stop (tray): ended nothing".
pub fn line(from: StopSource, ended: Ended) -> String {
    todo!("{from:?} {ended:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_where_it_came_from_and_what_it_ended() {
        let all = Ended {
            speech: true,
            listening: true,
            turn: true,
            cards: true,
            background: true,
        };
        assert_eq!(
            line(StopSource::Shortcut, all),
            "stop (shortcut): ended speech, listening, turn, cards, chosen background task"
        );
        for (from, name) in [
            (StopSource::Shortcut, "shortcut"),
            (StopSource::Button, "button"),
            (StopSource::Tray, "tray"),
            (StopSource::Voice, "voice"),
            (StopSource::Pipe, "pipe"),
            (StopSource::Unsaid, "unsaid"),
        ] {
            let nothing = line(from, Ended::default());
            assert_eq!(nothing, format!("stop ({name}): ended nothing"));
        }
        let listening = Ended {
            listening: true,
            ..Ended::default()
        };
        assert_eq!(
            line(StopSource::Button, listening),
            "stop (button): ended listening"
        );
    }
}
