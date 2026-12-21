//! Announcing on-screen steps before they run (`voice.narrate_steps`, on under
//! the eyes-free profile): "Clicking Reply.", "Typing.", "Scrolling down.",
//! "Opening Mail.".
//!
//! [`step_line`] builds the words from the step's `message` (or its kind):
//! never coordinates, never the typed text, never a secret
//! (`memory::guard::redact`), cut to a few words like `question::read_back`.
//! [`Narrator::with_steps`](super::Narrator::with_steps) decides which steps
//! are announced: only the ones the agent runs unasked (`AgentEvent::Planned`'s
//! `StepPlan::Runs`, decided by the agent with its own step before): not the
//! ones it asks about, because the question already says it, nor the ones it
//! refuses (a secret to type). On the first step the model's own `say`
//! replaces the announcement (one line per step). [`StepPacer`] keeps a
//! fast run of steps from piling up speech: an announcement that comes too soon
//! after the last, or while the voice is still talking, is dropped.
//!
//! The step waits for its announcement to start (`cue.rs`: the longer of the
//! pace's pause and the announcement's first audio, at most 2 s), so it is
//! heard before the step runs even with a slow voice; under
//! `control.pace = "guided"` the announcement plays during the pause, and the
//! two do not add up.

use cc_core::action::{Action, ActionKind};
use std::time::{Duration, Instant};

/// Most words in an announcement.
pub const MAX_WORDS: usize = 8;

/// The shortest time between two announcements.
pub const MIN_GAP: Duration = Duration::from_millis(1500);

/// What to say before `action` runs, if it is an on-screen step.
pub fn step_line(action: &Action) -> Option<String> {
    let message = action.message.as_deref().unwrap_or("");
    let line = match action.action {
        ActionKind::Click => described(message, "Clicking"),
        // Never the text: it may be a message, a password or a secret.
        ActionKind::Type => "Typing".to_string(),
        ActionKind::Scroll => match action.pixels {
            Some(p) if p < 0 => "Scrolling down".to_string(),
            Some(p) if p > 0 => "Scrolling up".to_string(),
            _ => "Scrolling".to_string(),
        },
        ActionKind::Key => described(message, "Pressing"),
        ActionKind::Tool if action.name.as_deref() == Some("open_app") => {
            let name = action
                .args
                .as_ref()
                .and_then(|a| a["name"].as_str())
                .map(|n| object(n, MAX_WORDS - 1))
                .unwrap_or_default();
            if name.is_empty() {
                "Opening the app".to_string()
            } else {
                format!("Opening {name}")
            }
        }
        _ => return None,
    };
    Some(format!("{line}."))
}

/// The verbs a step's message starts with, and how they are announced.
const VERBS: &[(&str, &str)] = &[
    ("click", "Clicking"),
    ("double-click", "Double-clicking"),
    ("tap", "Tapping"),
    ("press", "Pressing"),
    ("open", "Opening"),
    ("close", "Closing"),
    ("select", "Selecting"),
    ("choose", "Choosing"),
    ("pick", "Picking"),
    ("check", "Checking"),
    ("uncheck", "Unchecking"),
    ("expand", "Expanding"),
    ("go", "Going"),
    ("switch", "Switching"),
    ("focus", "Focusing"),
    ("start", "Starting"),
    ("play", "Playing"),
    ("pause", "Pausing"),
    ("search", "Searching"),
];

/// "Click the Send button." as "Clicking the Send button": the message's verb
/// as an -ing word, then its object cut short. A message that does not start
/// with a known verb is not read at all (`fallback` alone).
fn described(message: &str, fallback: &str) -> String {
    let safe = cc_core::memory::guard::redact(message);
    let mut words = safe.split_whitespace();
    let Some(first) = words.next() else {
        return fallback.to_string();
    };
    let verb = first
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
        .to_lowercase();
    let ing = VERBS
        .iter()
        .find(|(v, _)| *v == verb)
        .map(|(_, ing)| (*ing).to_string())
        .or_else(|| {
            // Already "Clicking …".
            (verb.len() > 4 && verb.ends_with("ing")).then(|| capitalized(&verb))
        });
    let Some(ing) = ing else {
        return fallback.to_string();
    };
    let rest: Vec<&str> = words.collect();
    let what = object(&rest.join(" "), MAX_WORDS - 1);
    if what.is_empty() {
        ing
    } else {
        format!("{ing} {what}")
    }
}

/// At most `max` words of `text`, without numbers that may be coordinates
/// (and the "at" before them), quotes or a trailing full stop.
fn object(text: &str, max: usize) -> String {
    let mut kept: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let clean: String = word
            .chars()
            .filter(|c| !matches!(c, '\'' | '"' | '‘' | '’' | '“' | '”'))
            .collect();
        let bare = clean.trim_matches(|c: char| !c.is_alphanumeric());
        if bare.is_empty() {
            continue;
        }
        if bare.chars().any(|c| c.is_ascii_digit()) && bare.contains(['.', ',']) || is_number(bare)
        {
            if kept.last().is_some_and(|w| w.eq_ignore_ascii_case("at")) {
                kept.pop();
            }
            continue;
        }
        kept.push(clean.trim_end_matches([',', ';', ':']).to_string());
    }
    kept.truncate(max);
    kept.join(" ")
        .trim_end_matches(['.', '!', '?', ',', ':', ';'])
        .to_string()
}

fn is_number(word: &str) -> bool {
    word.chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
}

fn capitalized(word: &str) -> String {
    let mut c = word.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Drops announcements that would pile up.
#[derive(Debug)]
pub struct StepPacer {
    gap: Duration,
    last: Option<Instant>,
}

impl StepPacer {
    pub fn new(gap: Duration) -> Self {
        Self { gap, last: None }
    }

    /// Whether an announcement may be spoken at `now`; `speaking` is true while
    /// the voice is still saying something (the queue is behind).
    pub fn admit(&mut self, now: Instant, speaking: bool) -> bool {
        if speaking {
            return false;
        }
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < self.gap)
        {
            return false;
        }
        self.last = Some(now);
        true
    }
}

impl Default for StepPacer {
    fn default() -> Self {
        Self::new(MIN_GAP)
    }
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
