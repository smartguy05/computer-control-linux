//! `doctor`'s lines about the copy that is running, which the checks of the
//! extensions say nothing about: they can be fine while a copy started before
//! them shows neither pill nor tray icon (2026-12-23: "All good").
//!
//! It is asked over its socket (`status`, one line of JSON). ccwin has a
//! `status` of its own on its pipe with other facts: neither reads the other's.
#![cfg_attr(not(test), expect(dead_code, reason = "not implemented yet"))]

use super::stt::Line;

/// What the running copy knows of itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Status {
    /// The overlay extension is connected.
    pub overlay: bool,
    /// A tray host shows the icon.
    pub tray: bool,
}

/// What is expected of it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wanted {
    /// The extension is installed.
    pub overlay: bool,
    /// `ui.tray`.
    pub tray: bool,
}

/// The lines for its `reply` to `status`; `None`: no copy is running.
pub(super) fn lines(reply: Option<&str>, wanted: Wanted) -> Vec<Line> {
    let _ = (wanted.overlay, wanted.tray);
    todo!("what {reply:?} means")
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: Wanted = Wanted {
        overlay: true,
        tray: true,
    };

    fn of(overlay: bool, tray: bool, wanted: Wanted) -> Vec<Line> {
        let reply = serde_json::to_string(&Status { overlay, tray }).unwrap();
        lines(Some(&reply), wanted)
    }

    fn problem(line: &Line) -> bool {
        matches!(line, Line::Problem(..))
    }

    #[test]
    fn a_copy_that_shows_everything_is_fine() {
        let ok = of(true, true, BOTH);
        assert!(ok.iter().all(|l| matches!(l, Line::Ok(..))), "{ok:?}");
        assert_eq!(ok.len(), 2);
    }

    #[test]
    fn a_copy_without_its_pill_or_icon_is_a_problem() {
        let no_pill = of(false, true, BOTH);
        let no_icon = of(true, false, BOTH);
        for (lines, word) in [(no_pill, "overlay"), (no_icon, "tray")] {
            let bad: Vec<_> = lines.iter().filter(|l| problem(l)).collect();
            assert!(
                matches!(bad.as_slice(), [Line::Problem(what, _)] if what.contains(word)),
                "{lines:?}"
            );
        }
        // Not installed, or turned off: nothing is missing.
        let none = Wanted {
            overlay: false,
            tray: false,
        };
        assert!(!of(false, false, none).iter().any(problem));
    }

    #[test]
    fn no_copy_or_an_older_one_is_said_and_is_no_problem() {
        for reply in [None, Some("unknown command"), Some("")] {
            let said = lines(reply, BOTH);
            assert!(
                matches!(said.as_slice(), [Line::Note(..)]),
                "{reply:?}: {said:?}"
            );
        }
    }
}
