//! Where a background task's step happens, for its approval card and question
//! (`confirm::PlaceSource`), followed from the task's own steps. Only a place
//! known to be current is given; anything else is `None` (the card then says
//! no place, never a wrong one):
//! - `open_app` focuses that app (the browser's name: the browser), `open`
//!   with a web link focuses the browser, `open` with a file or folder
//!   focuses an app it cannot name, Ctrl+Alt+T opens a terminal (GNOME's
//!   chord), and any other chord with Alt or Super (Alt+Tab, Super) or one
//!   that closes a window (Ctrl+W, Ctrl+Q) may switch to any window;
//! - a click may land on another window once the task has opened more than
//!   one; typing, scrolling and other keys stay in the focused window;
//! - the browser's place is its current page's site (`BackDesk::current_url`,
//!   host only), and only while the browser is the one focused.
//!
//! The step under review may already have been followed or not (events are
//! followed as they arrive): it is asked where it happens before it runs, so
//! its own effect is left out ([`TaskPlace::place`]).

use crate::confirm::PlaceSource;
use async_trait::async_trait;
use cc_core::action::about::Place;
use cc_core::action::keys::{Key, Modifier, parse_chord};
use cc_core::traits::BackDesk;
use cc_core::{Action, ActionKind, AgentEvent};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// The longest app name kept (it comes from the model's step).
const MAX_APP_CHARS: usize = 40;

/// The name Ctrl+Alt+T's terminal is given.
const TERMINAL: &str = "Terminal";

/// What has the back desk's focus, as far as the task's steps tell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Focus {
    #[default]
    Unknown,
    /// The task's browser: the place is its page's site.
    Browser,
    App(String),
}

#[derive(Default)]
struct State {
    focus: Focus,
    /// The windows the task opened (the browser once): with more than one, a
    /// click may switch between them.
    opened: HashSet<String>,
    /// The last step followed and the focus before it.
    last: Option<(Action, Focus)>,
}

/// The back desk's place, followed from the background task's steps.
pub struct TaskPlace {
    desk: Arc<dyn BackDesk>,
    state: Mutex<State>,
}

impl TaskPlace {
    pub fn new(desk: Arc<dyn BackDesk>) -> Self {
        Self {
            desk,
            state: Mutex::new(State::default()),
        }
    }

    /// Follow a background task's event: a new task starts with nothing known,
    /// each planned step may change the focus.
    pub fn note(&self, event: &AgentEvent) {
        let mut st = self.state.lock().unwrap();
        match event {
            AgentEvent::Started { .. } => *st = State::default(),
            AgentEvent::Planned { action, .. } => {
                let before = st.focus.clone();
                follow(&mut st, action);
                st.last = Some((action.clone(), before));
            }
            _ => {}
        }
    }

    /// The focus `step` (after `previous`) runs in: the one before it when it
    /// was already followed. A step repeated (`previous == step`) changes the
    /// focus no further, so the current one is right then, whichever was
    /// followed.
    fn focus_for(&self, step: &Action, previous: Option<&Action>) -> Focus {
        let st = self.state.lock().unwrap();
        match &st.last {
            Some((last, before)) if last == step && previous != Some(step) => before.clone(),
            _ => st.focus.clone(),
        }
    }
}

/// `action`'s effect on the focus.
fn follow(st: &mut State, action: &Action) {
    match action.action {
        ActionKind::Tool => {
            if let Some((focus, window)) = opened(action) {
                st.focus = focus;
                st.opened.insert(window);
            }
        }
        ActionKind::Key => match chord_effect(action.text.as_deref().unwrap_or("")) {
            Chord::Stays => {}
            Chord::Terminal => {
                st.focus = Focus::App(TERMINAL.into());
                st.opened.insert(TERMINAL.to_lowercase());
            }
            Chord::Switches => st.focus = Focus::Unknown,
        },
        ActionKind::Click if st.opened.len() > 1 => st.focus = Focus::Unknown,
        _ => {}
    }
}

/// What a tool step opens: the focus after it and the window's key.
fn opened(action: &Action) -> Option<(Focus, String)> {
    let arg = |name: &str| {
        action
            .args
            .as_ref()
            .and_then(|a| a.get(name))
            .and_then(|n| n.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string()
    };
    match action.name.as_deref() {
        Some("open_app") => {
            let name: String = cc_core::memory::guard::redact(&arg("name"))
                .chars()
                .take(MAX_APP_CHARS)
                .collect();
            Some(if name.is_empty() {
                (Focus::Unknown, "app ?".into())
            } else if is_browser(&name) {
                (Focus::Browser, "browser".into())
            } else {
                (Focus::App(name.clone()), name.to_lowercase())
            })
        }
        Some("open") => {
            let target = arg("target");
            Some(if is_web(&target) {
                (Focus::Browser, "browser".into())
            } else {
                // A file or folder opens in an app this cannot name.
                (Focus::Unknown, format!("open {target}"))
            })
        }
        _ => None,
    }
}

fn is_web(target: &str) -> bool {
    let t = target.to_ascii_lowercase();
    t.starts_with("http://") || t.starts_with("https://")
}

/// The back desk's browser is Chrome (`BackDesk::launch` starts it for these).
fn is_browser(name: &str) -> bool {
    let n = name.to_lowercase();
    ["chrome", "chromium", "browser"]
        .iter()
        .any(|b| n.contains(b))
}

enum Chord {
    /// Typing or a key inside the focused window.
    Stays,
    /// Ctrl+Alt+T: GNOME's chord for a terminal.
    Terminal,
    /// It may switch to any window (or close the focused one).
    Switches,
}

fn chord_effect(text: &str) -> Chord {
    let Ok(chord) = parse_chord(text) else {
        // Not understood: it may have done anything.
        return Chord::Switches;
    };
    let has = |m| chord.modifiers.contains(&m);
    if has(Modifier::Ctrl) && has(Modifier::Alt) && chord.key == Some(Key::Char('t')) {
        return Chord::Terminal;
    }
    let closes = has(Modifier::Ctrl) && matches!(chord.key, Some(Key::Char('w' | 'q')));
    if has(Modifier::Alt) || has(Modifier::Super) || closes {
        Chord::Switches
    } else {
        Chord::Stays
    }
}

#[async_trait]
impl PlaceSource for TaskPlace {
    async fn place(&self, step: &Action, previous: Option<&Action>) -> Option<Place> {
        match self.focus_for(step, previous) {
            Focus::App(app) => Some(Place::App(app)),
            Focus::Browser => Place::site_of(&self.desk.current_url().await?),
            Focus::Unknown => None,
        }
    }
}

#[cfg(test)]
mod tests;
