//! Where the turn's own steps have put the keyboard, and whether the line
//! there is empty: followed from the last window they opened. Anything that
//! may have moved the keyboard or left text (a click, Tab, a paste, a window
//! that was already open) makes it unknown, and an unknown place asks.

use super::Step;
use crate::action::command::readonly::{Local, returns_to_the_prompt};
use crate::action::keys::{Key, Modifier, parse_chord};
use crate::action::{Action, ActionKind};

/// Where typed text goes, when the steps prove it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// A terminal's prompt.
    Terminal,
    /// The file manager's location box.
    FilesLocation,
    /// The browser's address bar.
    AddressBar,
    /// The browser's save dialog.
    SaveDialog,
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
    let mut at = None;
    for step in steps {
        at = follow(at, step, local);
    }
    at.filter(|k: &Keyboard<'_>| k.text == Text::Empty)?.place
}

fn follow<'a>(at: Option<Keyboard<'a>>, step: &Step<'a>, local: Local<'_>) -> Option<Keyboard<'a>> {
    let done = step.outcome == "ok";
    match step.action.action {
        // Notes the loop records for the model, and steps that only look.
        ActionKind::Done | ActionKind::Look | ActionKind::Scroll => at,
        ActionKind::Tool => opened(step).map(Keyboard::new),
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

/// The window a tool step opened anew, from the tool's own words
/// (`cc-tools` `apps.rs`): "Launched X" and nothing after it. "Switched to X"
/// may hold half a line of his, "may stay behind" may not have the keyboard.
fn opened(step: &Step<'_>) -> Option<Window> {
    match step.action.name.as_deref()? {
        "open_app" => {
            let name = step.outcome.strip_prefix("ok: Launched ")?.to_lowercase();
            WINDOWS.iter().find(|(n, _)| *n == name).map(|(_, w)| *w)
        }
        "open" => {
            let target = step.outcome.strip_prefix("ok: Opened ")?;
            let web = target.starts_with("https://") || target.starts_with("http://");
            web.then_some(Window::Browser)
        }
        _ => None,
    }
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

fn pressed<'a>(at: Option<Keyboard<'a>>, action: &Action) -> Option<Keyboard<'a>> {
    let chord = parse_chord(action.text.as_deref().unwrap_or("")).ok()?;
    let boxed = |k: Keyboard<'a>, place| {
        Some(Keyboard {
            place: Some(place),
            text: Text::Empty,
            ..k
        })
    };
    match (chord.modifiers.as_slice(), chord.key) {
        // GNOME's chord for a new terminal.
        ([Modifier::Ctrl, Modifier::Alt], Some(Key::Char('t'))) => {
            Some(Keyboard::new(Window::Terminal))
        }
        // Clears a terminal's screen, not its line; elsewhere it selects
        // the whole location, which typing then replaces.
        ([Modifier::Ctrl], Some(Key::Char('l'))) => {
            let k = at?;
            match (k.window, k.place) {
                (Window::Terminal, _) => Some(k),
                (Window::Files, _) => boxed(k, Place::FilesLocation),
                (Window::Browser, Some(Place::SaveDialog)) => boxed(k, Place::SaveDialog),
                (Window::Browser, _) => boxed(k, Place::AddressBar),
            }
        }
        ([Modifier::Ctrl], Some(Key::Char('s'))) => {
            let k = at.filter(|k| k.window == Window::Browser)?;
            boxed(k, Place::SaveDialog)
        }
        _ => None,
    }
}
