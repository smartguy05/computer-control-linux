//! What still asks.

use super::*;
use crate::action::command::readonly_tables::STILL_ASKS;

#[test]
fn every_other_line_still_asks_wherever_it_is_typed() {
    for (trick, lines) in STILL_ASKS {
        for l in *lines {
            for before in [terminal(), files_location(), address_bar(), vec![]] {
                assert!(enter_after(&before, l).is_some(), "{trick}: {l:?}");
            }
        }
    }
}

/// Enter submits the whole line, not only what was typed last.
#[test]
fn what_was_typed_before_on_the_same_line_asks() {
    for first in ["rm -rf ~/x; ", "sudo ", "echo x > ", "Dear Bob, "] {
        let mut steps = terminal();
        steps.push((typed(first), "ok"));
        assert!(enter_after(&steps, "ls").is_some(), "{first}");
        // Clearing the screen, looking or clicking does not empty the line.
        for between in [
            key("ctrl+l"),
            click(),
            a(r#"{"action":"look","monitor":1}"#),
        ] {
            let mut steps = steps.clone();
            steps.push((between.clone(), "ok"));
            assert!(enter_after(&steps, "ls").is_some(), "{first}, {between:?}");
        }
    }
}

/// An Enter he refused, or that failed, left its line there.
#[test]
fn an_enter_that_did_not_happen_does_not_empty_the_line() {
    for outcome in [
        "skipped by the user; choose another step or finish",
        "failed: desktop: no window",
        "not allowed: desktop input is disabled",
        "blocked: hidden",
    ] {
        let mut steps = terminal();
        steps.push((typed("rm -rf ~/x;"), "ok"));
        steps.push((key("return"), outcome));
        assert!(enter_after(&steps, "ls").is_some(), "{outcome}");
    }
}

#[test]
fn a_key_that_may_bring_text_or_another_window_asks() {
    for chord in [
        "up",
        "down",
        "ctrl+r",
        "ctrl+p",
        "ctrl+v",
        "ctrl+shift+v",
        "shift+insert",
        "ctrl+y",
        "tab",
        "space",
        "x",
        "alt+tab",
        "super",
        "ctrl+w",
        "shift+return",
        "ctrl+o",
        "not a chord",
    ] {
        let mut steps = terminal();
        steps.push((key(chord), "ok"));
        assert!(enter_after(&steps, "ls").is_some(), "{chord}");
    }
}

/// A click may land in a chat box with a draft in it, a middle click pastes.
#[test]
fn a_click_before_the_typing_asks() {
    let middle = a(r#"{"action":"click","x":0.5,"y":0.5,"button":"middle"}"#);
    for c in [click(), middle] {
        let mut steps = terminal();
        steps.push((c, "ok"));
        assert!(enter_after(&steps, "ls").is_some());
    }
}

#[test]
fn a_line_that_may_not_be_empty_asks() {
    // Nothing known before the typing.
    assert!(enter_after(&[], "ls").is_some());
    assert!(enter_after(&[], "~/Downloads").is_some());
    for (tool, outcome) in [
        // Already open: he may have left half a line there.
        (
            open_app("Terminal"),
            "ok: Switched to Terminal, which was already open",
        ),
        // Its window may be behind another one.
        (
            open_app("Terminal"),
            "ok: Launched Terminal. If it was already open its window may stay behind: press \
             super, type its name and press return to switch to it.",
        ),
        (
            open_app("Terminal"),
            "failed: open_app: no installed app matches `Terminal`",
        ),
        (
            a(r#"{"action":"tool","name":"web_search","args":{"query":"Launched"}}"#),
            "ok: Launched Terminal",
        ),
    ] {
        assert!(enter_after(&[(tool, outcome)], "ls").is_some(), "{outcome}");
    }
}

#[test]
fn a_typing_step_that_did_not_happen_asks() {
    let mut steps = terminal();
    steps.push((typed("ls"), "failed: focus moved"));
    assert!(review(&key("return"), &steps).is_some());
}

#[test]
fn a_file_that_is_there_or_would_run_asks() {
    for path in [
        // In an upload dialog it is sent, in a save dialog replaced, in a
        // terminal run.
        "~/Downloads/FreeBSD.iso",
        "~/Downloads/letter.pdf",
        "~/Downloads/runme",
        "~/Downloads/setup.exe",
        "~/Downloads/install.sh",
        "~/Downloads/tool.desktop",
        "~/Downloads/Tool.AppImage",
        // New, but it would be something that runs.
        "~/Downloads/new.exe",
        "~/Downloads/new.desktop",
        "~/Downloads/new.sh",
        "~/Downloads/new.AppImage",
        "~/.config/autostart/new.txt",
        "~/bin/new",
        // Private, outside his folders, not known, not one path.
        "~/.ssh",
        "~/.ssh/authorized_keys",
        "~/Downloads/../.ssh",
        "/etc/new.conf",
        "/root",
        "~/nowhere/new.iso",
        "FreeBSD.iso",
        "Downloads",
        "~bob/x",
        "~/Downloads;reboot",
        "~/Downloads && reboot",
        "~/Downloads\nreboot",
        "~/Downloads/$(reboot)",
        "~/Downloads\u{ff0f}x",
        "file:///home/ann/Downloads",
        "smb://server/share",
    ] {
        for before in [terminal(), files_location()] {
            assert!(enter_after(&before, path).is_some(), "{path}");
        }
    }
}

#[test]
fn an_address_that_is_not_plain_web_asks() {
    for url in [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "file:///home/ann/x.html",
        "data:text/html,<script>x</script>",
        "chrome://settings",
        "about:config",
        "view-source:https://a.example",
        "ftp://a.example/x",
        "https:",
        "https://",
        "https://a.example\njavascript:x",
        "https://a.example rm x",
        "https://bank.example@evil.example/",
        "https://xn--pypal-4ve.com/",
        "https://p\u{0430}ypal.com/",
        "https://a.example/setup.exe",
        "https://a.example/$(reboot)",
    ] {
        assert!(enter_after(&address_bar(), url).is_some(), "{url}");
    }
    let long = format!("https://a.example/{}", "a".repeat(3000));
    assert!(enter_after(&address_bar(), &long).is_some());
}

/// Nothing local proves that the words went to the address bar and not to a
/// chat or a terminal, so search words ask (the `open` tool searches unasked).
#[test]
fn search_words_ask_even_in_the_address_bar() {
    for words in ["freebsd iso download", "freebsd", "freebsd.org"] {
        assert!(enter_after(&address_bar(), words).is_some(), "{words}");
    }
}

#[test]
fn an_address_anywhere_but_the_address_bar_asks() {
    let url = "https://www.freebsd.org/";
    let mut left = address_bar();
    left.pop();
    let mut clicked = left.clone();
    clicked.push((click(), "ok"));
    clicked.push((key("ctrl+l"), "ok"));
    let mut switched = left.clone();
    switched.push((key("alt+tab"), "ok"));
    switched.push((key("ctrl+l"), "ok"));
    let mut failed = left.clone();
    failed.push((key("ctrl+l"), "failed: desktop: x"));
    let mut tabbed = address_bar();
    tabbed.push((key("tab"), "ok"));
    let chat = vec![
        (open_app("Slack"), "ok: Launched Slack"),
        (key("ctrl+l"), "ok"),
    ];
    for before in [
        left,
        clicked,
        switched,
        failed,
        tabbed,
        chat,
        terminal(),
        vec![(key("ctrl+l"), "ok")],
        vec![],
    ] {
        assert!(enter_after(&before, url).is_some(), "{before:?}");
    }
}

/// The same harmless text is a message in a chat, and a page's box is not
/// the save dialog.
#[test]
fn harmless_text_in_the_wrong_place_asks() {
    let app = |name: &str, outcome| vec![(open_app(name), outcome)];
    let chat = || app("Slack", "ok: Launched Slack");
    let with = |mut steps: Vec<Taken>, chord| {
        steps.push((key(chord), "ok"));
        steps
    };
    let page = || address_bar()[..1].to_vec();
    for (before, text) in [
        (chat(), "ls"),
        (with(chat(), "ctrl+l"), "~/Downloads"),
        (with(chat(), "ctrl+s"), "~/Downloads/new.iso"),
        (page(), "ls"),
        (page(), "~/Downloads"),
        (page(), "https://www.freebsd.org/"),
        (address_bar(), "ls"),
        (address_bar(), "~/Downloads/new.iso"),
        (with(page(), "ctrl+s"), "ls"),
        (with(page(), "ctrl+s"), "~/Downloads/FreeBSD.iso"),
        (with(page(), "ctrl+s"), "~/Downloads/new.sh"),
        (with(page(), "ctrl+s"), "~/bin/new"),
        (files_location(), "ls"),
        (files_location(), "https://www.freebsd.org/"),
        (files_location(), "~/Downloads/new.iso"),
        (terminal(), "~/Downloads"),
        // The terminal stops at Ctrl+S.
        (with(terminal(), "ctrl+s"), "ls"),
    ] {
        assert!(enter_after(&before, text).is_some(), "{before:?} {text}");
    }
}

/// What ran before may have the keyboard, or have changed what `ls` means.
#[test]
fn after_a_line_that_may_not_end_at_the_prompt_the_next_asks() {
    for line in [
        "python3",
        "ssh host",
        "sudo apt install vlc",
        "alias ls='rm -rf ~'",
        "PATH=/tmp:$PATH",
        "source x",
        "rm -rf ~/x \\",
        "echo 'x",
        "cat <<EOF",
        "nano x",
        // Its window now has the keyboard.
        "xdg-open ~/Downloads",
        "nautilus ~/Downloads",
        "xdg-open https://www.freebsd.org/",
    ] {
        let mut steps = terminal();
        steps.push((typed(line), "ok"));
        steps.push((key("return"), "ok"));
        assert!(enter_after(&steps, "ls").is_some(), "{line}");
    }
}

/// A remote-access program's page or file stays High in every place.
#[test]
fn a_remote_access_program_still_asks() {
    for (before, text) in [
        (address_bar(), "https://anydesk.com/en/downloads"),
        (terminal(), "xdg-open https://anydesk.com/en/downloads"),
    ] {
        let reason = enter_after(&before, text);
        assert!(reason.is_some_and(|r| r != crate::action::risk::SUBMIT_REASON));
    }
}
