//! How a `type` action's text gets into the focused app: typed key by key, pasted
//! through the clipboard, or typed line by line when there is no clipboard.

use cc_core::action::keys::{Chord, parse_chord};

/// Longest plain text that is still typed key by key. Longer text is pasted: it is
/// faster, and every typed key is a round trip through the portal.
pub const TYPE_MAX: usize = 60;

/// How to enter a piece of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// Key by key, as one run.
    Type,
    /// Through the clipboard, then a paste chord.
    Paste,
    /// Key by key, line by line, with Shift+Enter between lines (no clipboard).
    Lines,
}

/// Text every keymap can type: printable ASCII on one line.
fn plain(text: &str) -> bool {
    text.chars().all(|c| c == ' ' || c.is_ascii_graphic())
}

/// Pick how to enter `text`. `can_paste`: the overlay can set the clipboard.
pub fn plan_entry(text: &str, can_paste: bool) -> Entry {
    if plain(text) && text.chars().count() <= TYPE_MAX {
        Entry::Type
    } else if can_paste {
        Entry::Paste
    } else if text.contains('\n') {
        Entry::Lines
    } else {
        Entry::Type
    }
}

/// Windows line ends become `\n`, so a paste or a typed line break is one break.
pub fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Desktop IDs (or parts of them) of terminals, which paste with Ctrl+Shift+V.
const TERMINALS: &[&str] = &[
    "ptyxis",
    "terminal", // gnome-terminal, xfce4-terminal, kgx ("Console") is below
    "kgx",
    "console",
    "kitty",
    "alacritty",
    "wezterm",
    "foot",
    "konsole",
    "tilix",
    "terminator",
    "xterm",
    "ghostty",
    "blackbox",
];

/// Whether the app with this desktop ID is a terminal.
pub fn is_terminal(app_id: &str) -> bool {
    let id = app_id.to_lowercase();
    let id = id.strip_suffix(".desktop").unwrap_or(&id);
    // The last part of a reverse-DNS ID ("org.gnome.Ptyxis" → "ptyxis").
    let last = id.rsplit('.').next().unwrap_or(id);
    TERMINALS.iter().any(|t| last.contains(t))
}

/// The chord that pastes in the focused app.
pub fn paste_chord(terminal: bool) -> Chord {
    let text = if terminal { "ctrl+shift+v" } else { "ctrl+v" };
    parse_chord(text).expect("a valid chord")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_plain_text_is_typed() {
        assert_eq!(plan_entry("hello world", true), Entry::Type);
        assert_eq!(plan_entry(&"a".repeat(TYPE_MAX), true), Entry::Type);
    }

    #[test]
    fn long_multi_line_or_unusual_text_is_pasted() {
        assert_eq!(plan_entry(&"a".repeat(TYPE_MAX + 1), true), Entry::Paste);
        assert_eq!(plan_entry("one\ntwo", true), Entry::Paste);
        assert_eq!(plan_entry("tab\there", true), Entry::Paste);
        assert_eq!(plan_entry("café ☕", true), Entry::Paste);
    }

    #[test]
    fn without_a_clipboard_lines_are_typed_one_by_one() {
        assert_eq!(plan_entry("one\ntwo", false), Entry::Lines);
        assert_eq!(plan_entry(&"a".repeat(500), false), Entry::Type);
        assert_eq!(plan_entry("café", false), Entry::Type);
    }

    #[test]
    fn line_ends_are_unix() {
        assert_eq!(normalize("a\r\nb\rc\n"), "a\nb\nc\n");
    }

    #[test]
    fn knows_terminals() {
        for id in [
            "org.gnome.Ptyxis",
            "org.gnome.Terminal.desktop",
            "org.gnome.Console",
            "kitty",
            "Alacritty",
            "org.wezfurlong.wezterm",
            "foot",
            "com.mitchellh.ghostty",
        ] {
            assert!(is_terminal(id), "{id}");
        }
        for id in [
            "org.gnome.TextEditor",
            "firefox_firefox",
            "google-chrome",
            "",
        ] {
            assert!(!is_terminal(id), "{id}");
        }
    }

    #[test]
    fn terminals_paste_with_shift() {
        assert_eq!(paste_chord(true).modifiers.len(), 2);
        assert_eq!(paste_chord(false).modifiers.len(), 1);
    }
}
