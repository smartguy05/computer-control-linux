//! A step in words, for a question: "click Send", "press Ctrl+S",
//! "type “Dear Sam”". Never coordinates, never a secret value.

use super::read_back;
use crate::action::{Action, ActionKind, Button};
use crate::memory::guard;

/// Whether `action` presses Enter (or Ctrl+Enter) right after a `type` step,
/// so it submits what was typed.
pub(super) fn is_submit_after_typing(action: &Action, previous: Option<&Action>) -> bool {
    action.action == ActionKind::Key
        && previous.is_some_and(|p| p.action == ActionKind::Type)
        && action
            .text
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .split('+')
            .any(|k| matches!(k.trim(), "return" | "enter" | "kp_enter"))
}

/// What the step does, as words that follow "Next I'll …" (no final full stop).
pub(super) fn describe(action: &Action) -> String {
    if action.action == ActionKind::Type {
        let text = read_back(action.text.as_deref().unwrap_or(""));
        return format!("type \u{201c}{}\u{201d}", text.trim_end_matches('.'));
    }
    if let Some(m) = action
        .message
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        return lower_first(guard::redact(m).trim_end_matches('.'));
    }
    match action.action {
        ActionKind::Key => format!(
            "press {}",
            chord_words(action.text.as_deref().unwrap_or(""))
        ),
        ActionKind::Click => {
            let how = match (
                action.double == Some(true),
                action.button.unwrap_or_default(),
            ) {
                (true, _) => "double-click",
                (false, Button::Right) => "right-click",
                (false, Button::Middle) => "middle-click",
                (false, Button::Left) => "click",
            };
            format!("{how} on the screen")
        }
        ActionKind::Scroll => match action.pixels.unwrap_or(0) {
            p if p > 0 => "scroll up".into(),
            _ => "scroll down".into(),
        },
        _ => "do the next step".into(),
    }
}

/// "ctrl+shift+s" → "Ctrl+Shift+S", "return" → "Enter".
pub(super) fn chord_words(chord: &str) -> String {
    chord
        .split('+')
        .map(|k| match k.trim().to_lowercase().as_str() {
            "return" | "enter" | "kp_enter" => "Enter".to_string(),
            "ctrl" | "control" => "Ctrl".into(),
            "super" | "meta" | "win" => "the Windows key".into(),
            "pageup" => "Page Up".into(),
            "pagedown" => "Page Down".into(),
            "escape" | "esc" => "Escape".into(),
            k if k.chars().count() == 1 => k.to_uppercase(),
            k => {
                let mut c = k.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// "Click Send" → "click Send", but "AnyDesk …" and "OK" stay as they are.
fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() => {
            a.to_lowercase().chain(s.chars().skip(1)).collect()
        }
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_in_words() {
        assert_eq!(chord_words("ctrl+s"), "Ctrl+S");
        assert_eq!(chord_words("shift+Delete"), "Shift+Delete");
        assert_eq!(chord_words("ctrl+Return"), "Ctrl+Enter");
    }

    #[test]
    fn messages_read_on_from_next_ill() {
        assert_eq!(lower_first("Click Send"), "click Send");
        assert_eq!(lower_first("OK button"), "OK button");
        assert_eq!(lower_first(""), "");
    }
}
