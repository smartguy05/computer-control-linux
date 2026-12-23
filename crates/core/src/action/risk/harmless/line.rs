//! Where the turn's own steps have put the keyboard, and whether the line
//! there is empty: followed from the last window they opened. Anything that
//! may have moved the keyboard or left text (a click, Tab, a paste, the user
//! taking over) makes it unknown, and an unknown place asks. Only a tool's own
//! words prove a window: a chord that was sent may have opened nothing.

use super::Step;
use crate::action::command::readonly::{Local, returns_to_the_prompt};
use crate::action::keys::{Key, Modifier, parse_chord};
use crate::action::{Action, ActionKind, notes};

/// Where typed text goes, when the steps prove it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// A terminal's prompt.
    Terminal,
    /// The file manager's location box.
    FilesLocation,
    /// The browser's address bar.
    AddressBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Window {
    Terminal,
    Files,
    Browser,
}

/// The names the app launcher gives them (its own, not the model's).
const WINDOWS: &[(&str, Window)] = &[
    ("terminal", Window::Terminal),
    ("gnome terminal", Window::Terminal),
    ("ptyxis", Window::Terminal),
    ("console", Window::Terminal),
    ("konsole", Window::Terminal),
    ("alacritty", Window::Terminal),
    ("kitty", Window::Terminal),
    ("ghostty", Window::Terminal),
    ("tilix", Window::Terminal),
    ("xterm", Window::Terminal),
    ("files", Window::Files),
    ("google chrome", Window::Browser),
    ("chromium", Window::Browser),
    ("chromium web browser", Window::Browser),
    ("firefox", Window::Browser),
    ("firefox web browser", Window::Browser),
    ("brave", Window::Browser),
    ("brave web browser", Window::Browser),
    ("microsoft edge", Window::Browser),
    ("vivaldi", Window::Browser),
];

/// What the line the keyboard is on holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Text<'a> {
    Empty,
    /// Exactly what one step typed on an empty line.
    Typed(&'a str),
    /// More than that: never known again until Enter or a new box.
    More,
}

#[derive(Debug, Clone, Copy)]
struct Keyboard<'a> {
    window: Window,
    /// The box inside the window; `None`: not known (a page, a file list).
    place: Option<Place>,
    text: Text<'a>,
}

impl Keyboard<'_> {
    fn new(window: Window) -> Self {
        Self {
            window,
            place: (window == Window::Terminal).then_some(Place::Terminal),
            text: Text::Empty,
        }
    }
}

/// The place whose line is empty after `steps`, if they prove one.
pub(super) fn empty_line(steps: &[Step<'_>], local: Local<'_>) -> Option<Place> {
    let mut turn = Turn::default();
    for step in steps {
        turn.follow(step, local);
    }
    turn.at.filter(|k| k.text == Text::Empty)?.place
}

/// What the steps so far have shown.
#[derive(Debug, Default)]
struct Turn<'a> {
    at: Option<Keyboard<'a>>,
    /// Text was typed and may still wait on a line somewhere: no window opened
    /// later is taken for a clean one, since it may be that line's.
    unfinished: bool,
    /// A terminal was opened, or may have been: opening it again may only
    /// bring its old line back.
    terminal: bool,
}

impl<'a> Turn<'a> {
    fn follow(&mut self, step: &Step<'a>, local: Local<'_>) {
        let before = self.at;
        self.at = match opened(step) {
            Some(new) => self.enter_window(new),
            None => follow(before, step, local),
        };
        let typed = step.action.action == ActionKind::Type;
        // Also when it failed: a part of it may be there.
        if self.at.is_none() && (typed || before.is_some_and(|k| k.text != Text::Empty)) {
            let sent = is_enter(step.action) && step.outcome == "ok";
            self.unfinished |= !sent;
        }
        self.terminal |= is_terminal_chord(step.action);
    }

    fn enter_window(&mut self, new: Opened) -> Option<Keyboard<'a>> {
        let seen_before = new.window == Window::Terminal
            && (std::mem::replace(&mut self.terminal, true) || new.was_open);
        self.unfinished |= self.at.is_some_and(|k| k.text != Text::Empty);
        (new.in_front && !seen_before && !self.unfinished).then(|| Keyboard::new(new.window))
    }
}

fn follow<'a>(at: Option<Keyboard<'a>>, step: &Step<'a>, local: Local<'_>) -> Option<Keyboard<'a>> {
    let done = step.outcome == "ok";
    match step.action.action {
        // A note the loop records for the model.
        ActionKind::Done => {
            at.filter(|_| notes::changes_nothing(step.action.message.as_deref().unwrap_or("")))
        }
        ActionKind::Look | ActionKind::Scroll => at,
        ActionKind::Type => {
            let k = at.filter(|_| done)?;
            let text = match k.text {
                Text::Empty => Text::Typed(step.action.text.as_deref().unwrap_or("")),
                _ => Text::More,
            };
            Some(Keyboard { text, ..k })
        }
        ActionKind::Key if is_enter(step.action) => {
            let k = at?;
            // Refused or failed: what was typed is still there.
            if done { entered(k, local) } else { Some(k) }
        }
        ActionKind::Key if done => pressed(at, step.action),
        _ => None,
    }
}

/// A window a tool step opened or brought forward.
struct Opened {
    window: Window,
    /// It has the keyboard: the tool said nothing against it.
    in_front: bool,
    /// It was there before, with whatever was left in it.
    was_open: bool,
}

/// The window a tool step opened, from the tool's own words (`cc-tools`
/// `apps.rs`): "Launched X" with nothing after it is a new window, "Switched to
/// X, which was already open" one with the keyboard; "Opened URL" with nothing
/// after it shows the page in front.
fn opened(step: &Step<'_>) -> Option<Opened> {
    if step.action.action != ActionKind::Tool {
        return None;
    }
    let said = step.outcome.strip_prefix("ok: ")?;
    match step.action.name.as_deref()? {
        "open_app" => {
            let launched = said.strip_prefix("Launched ");
            let name = launched.or_else(|| said.strip_prefix("Switched to "))?;
            let was_open = launched.is_none();
            let end = if was_open {
                ", which was already open"
            } else {
                ""
            };
            let lower = name.to_lowercase();
            // The longest name first: "firefox" also starts "firefox web browser".
            let (known, window) = WINDOWS
                .iter()
                .filter(|(n, _)| {
                    lower
                        .strip_prefix(n)
                        .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
                })
                .max_by_key(|(n, _)| n.len())?;
            Some(Opened {
                window: *window,
                in_front: lower[known.len()..] == *end,
                was_open,
            })
        }
        "open" => {
            let target = said.strip_prefix("Opened ")?;
            let web = target.starts_with("https://") || target.starts_with("http://");
            web.then(|| Opened {
                window: Window::Browser,
                in_front: !target.contains(char::is_whitespace),
                was_open: true,
            })
        }
        _ => None,
    }
}

/// GNOME's chord for a new terminal. Being sent does not show that one opened.
fn is_terminal_chord(action: &Action) -> bool {
    action.action == ActionKind::Key
        && parse_chord(action.text.as_deref().unwrap_or("")).is_ok_and(|c| {
            c.modifiers.contains(&Modifier::Ctrl)
                && c.modifiers.contains(&Modifier::Alt)
                && c.key == Some(Key::Char('t'))
        })
}

/// Enter alone, by any of its names.
pub(super) fn is_enter(action: &Action) -> bool {
    let chord = action.text.as_deref().unwrap_or("").trim().to_lowercase();
    action.action == ActionKind::Key && matches!(chord.as_str(), "return" | "enter" | "kp_enter")
}

fn entered<'a>(k: Keyboard<'a>, local: Local<'_>) -> Option<Keyboard<'a>> {
    match (k.window, k.text) {
        (Window::Terminal, Text::Typed(line)) if !returns_to_the_prompt(line, local) => None,
        (Window::Terminal, Text::More) => None,
        (Window::Terminal, _) => Some(Keyboard::new(k.window)),
        // The box is done with: the page or the list has the keyboard.
        _ => Some(Keyboard {
            place: None,
            text: Text::Empty,
            ..k
        }),
    }
}

/// Only Ctrl+L keeps the place known. Not Ctrl+S: a page may take it for
/// itself and keep the keyboard, and nothing here shows that a dialog opened.
fn pressed<'a>(at: Option<Keyboard<'a>>, action: &Action) -> Option<Keyboard<'a>> {
    let chord = parse_chord(action.text.as_deref().unwrap_or("")).ok()?;
    if chord.modifiers.as_slice() != [Modifier::Ctrl] || chord.key != Some(Key::Char('l')) {
        return None;
    }
    let k = at?;
    // Clears a terminal's screen, not its line; elsewhere it selects the whole
    // location, which typing then replaces.
    let place = match k.window {
        Window::Terminal => return Some(k),
        Window::Files => Place::FilesLocation,
        Window::Browser => Place::AddressBar,
    };
    Some(Keyboard {
        place: Some(place),
        text: Text::Empty,
        ..k
    })
}
