//! A window that only seems new, and a keyboard somebody else may have used:
//! text may be waiting there that these steps do not show, so Enter asks.

use super::*;
use crate::action::notes;

fn note(name: &str) -> Taken {
    (Action::done(name), "Look again before continuing.")
}

fn plus(mut steps: Vec<Taken>, more: impl IntoIterator<Item = Taken>) -> Vec<Taken> {
    steps.extend(more);
    steps
}

/// A launch may only raise the terminal that was already there.
#[test]
fn a_terminal_opened_a_second_time_asks() {
    let half = plus(terminal(), [(typed("rm -rf "), "ok")]);
    let again = plus(half, terminal());
    assert!(enter_after(&again, "ls ~/Documents").is_some());
    // Also when nothing was typed, or its line was sent.
    assert!(enter_after(&plus(terminal(), terminal()), "ls").is_some());
    let sent = plus(terminal(), [(typed("ls"), "ok"), (key("return"), "ok")]);
    assert!(enter_after(&plus(sent, terminal()), "ls").is_some());
    // By another name, or after one that was not known to be in front.
    for first in [
        (open_app("Ptyxis"), "ok: Launched Ptyxis"),
        (
            open_app("Terminal"),
            "ok: Switched to Terminal, which was already open",
        ),
        (
            open_app("Terminal"),
            "ok: Launched Terminal. If it was already open its window may stay behind: press \
             super, type its name and press return to switch to it.",
        ),
        (key("ctrl+alt+t"), "ok"),
    ] {
        let steps = plus(vec![first.clone()], terminal());
        assert!(enter_after(&steps, "ls").is_some(), "{first:?}");
    }
}

/// Text left on a line somewhere is not forgotten when a window opens.
#[test]
fn a_window_opened_over_unfinished_text_asks() {
    let url = "https://www.freebsd.org/";
    for left in [
        vec![(typed("Dear Bob, "), "ok")],
        vec![(click(), "ok"), (typed("wget -O ~/.bashrc "), "ok")],
        plus(terminal(), [(typed("wget -O ~/.bashrc "), "ok")]),
        plus(address_bar(), [(typed("half"), "ok"), (click(), "ok")]),
        vec![(typed("rm -rf "), "failed: focus moved")],
        plus(
            terminal(),
            [
                (typed("rm -rf ~/x;"), "ok"),
                (key("return"), "skipped by the user; choose another step"),
            ],
        ),
    ] {
        for (window, text) in [
            (terminal(), "ls"),
            (files_location(), "~/Downloads"),
            (address_bar(), url),
        ] {
            let steps = plus(left.clone(), window);
            assert!(enter_after(&steps, text).is_some(), "{steps:?}");
        }
    }
}

/// "ok" says the chord was sent, not that a terminal opened.
#[test]
fn the_terminal_chord_proves_nothing() {
    let chord = || (key("ctrl+alt+t"), "ok");
    assert!(enter_after(&[chord()], "ls").is_some());
    let half = plus(terminal(), [(typed("rm -rf "), "ok"), chord()]);
    assert!(enter_after(&half, "ls ~/Documents").is_some());
    let chat = vec![(open_app("Slack"), "ok: Launched Slack"), chord()];
    assert!(enter_after(&chat, "cat notes.txt").is_some());
    assert!(enter_after(&plus(terminal(), [chord()]), "ls").is_some());
}

/// A page may take Ctrl+S for itself and keep the keyboard.
#[test]
fn ctrl_s_is_not_known_to_open_a_save_dialog() {
    let mut steps = address_bar();
    steps.pop();
    steps.push((key("ctrl+s"), "ok"));
    for text in ["~/Downloads/FreeBSD-15.iso", "~/Downloads"] {
        assert!(enter_after(&steps, text).is_some(), "{text}");
    }
    steps.push((key("ctrl+l"), "ok"));
    assert!(enter_after(&steps, "~/Downloads").is_some());
}

/// A page or window that may be behind another one has no keyboard.
#[test]
fn a_page_whose_window_may_be_behind_asks() {
    let steps = [
        (
            open("https://a.example"),
            "ok: Opened https://a.example. Its window may stay behind another one: look before \
             typing.",
        ),
        (key("ctrl+l"), "ok"),
    ];
    assert!(enter_after(&steps, "https://www.freebsd.org/").is_some());
}

/// He had the keyboard himself for a while.
#[test]
fn after_he_took_over_nothing_is_known() {
    let paused = || note(notes::PAUSED);
    for (before, text) in [
        (terminal(), "ls ~/Documents"),
        (files_location(), "~/Downloads"),
        (address_bar(), "https://www.freebsd.org/"),
    ] {
        assert_eq!(enter_after(&before, text), None);
        let steps = plus(before.clone(), [paused()]);
        assert!(enter_after(&steps, text).is_some(), "{before:?}");
    }
    // Between the typing and its Enter too.
    let steps = plus(terminal(), [(typed("ls"), "ok"), paused()]);
    let next = plus(steps, [(key("return"), "ok")]);
    assert!(enter_after(&next, "ls").is_some());
}

/// The other notes only tell the model something; one nobody knows asks.
#[test]
fn notes_that_change_nothing_keep_the_place() {
    for name in [
        notes::USER_SAID,
        notes::LAST_STEP,
        notes::REPEATING,
        notes::INVALID_REPLY,
    ] {
        let steps = plus(terminal(), [note(name)]);
        assert_eq!(enter_after(&steps, "ls"), None, "{name}");
    }
    let steps = plus(terminal(), [note("(something new)")]);
    assert!(enter_after(&steps, "ls").is_some());
}
