//! The action model: one JSON object per model step.
//!
//! Coordinates are **fractions** `0.0..=1.0` of the screenshot the model saw, origin
//! top-left, y down. The desktop crate maps fractions to real pixels, so this crate
//! never needs to know about monitors or scaling. See `docs/ACTIONS.md`.

pub mod about;
pub mod command;
pub mod keys;
mod kind;
pub mod notes;
mod pace;
pub mod parse;
pub mod risk;
pub mod shape;
pub mod stream;

pub use kind::ActionKind;
pub use pace::Pace;
pub use parse::{extract_json_object, parse_action};
pub use shape::{MonitorPick, Shape};
pub use stream::DoneMessage;

use crate::error::{CoreError, Result};
use serde::{Deserialize, Serialize};

/// Longest `type` text accepted in one step. Long or multi-line text is pasted
/// through the clipboard by the desktop, not typed key by key.
pub const MAX_TYPE_CHARS: usize = 4000;
/// Largest scroll magnitude per step, in pixels.
pub const MAX_SCROLL: i32 = 1200;
/// Longest message accepted from the model.
pub const MAX_MESSAGE_CHARS: usize = 4096;
/// Longest spoken `say` line; longer ones are cut, not rejected.
pub const MAX_SAY_CHARS: usize = 160;

/// Mouse button for `click`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    #[default]
    Left,
    Right,
    Middle,
}

/// A point as fractions of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A rectangle as fractions of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One step requested by the model.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Action {
    pub action: ActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Text for `type`, or the key chord for `key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Scroll amount for `scroll` (positive = up).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<Button>,
    /// `true` for a double click.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double: Option<bool>,
    /// Tool name for `tool`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Tool arguments for `tool`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<serde_json::Value>,
    /// Marks for `annotate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shapes: Option<Vec<Shape>>,
    /// The monitor for `look`: a number from 1, or "all".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor: Option<MonitorPick>,
    /// Short explanation, or the final answer for `done`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The model marks steps that are hard to undo (send, delete, buy, …) so the
    /// user gets a review pause under `confirm = "risky"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<bool>,
    /// A short line spoken as the step starts, for work the user cannot see ("Checking
    /// tomorrow's weather.") or a summary at the start of a longer task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub say: Option<String>,
    /// The step starts a download, a copy or unpacking into this folder, when
    /// its other words may not show it (`crate::transfer::starts`): the app
    /// then tells the user when that is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saves_to: Option<String>,
    /// The step gets a tool that lets someone else use the computer, though its
    /// own words may not say so: set by the loop from his request and the steps
    /// before it, never by the model.
    #[serde(skip)]
    pub lets_in: bool,
}

impl Action {
    /// A `done` action with `message`.
    pub fn done(message: impl Into<String>) -> Self {
        Self {
            action: ActionKind::Done,
            message: Some(message.into()),
            ..Self::default()
        }
    }

    /// The point of a positional action, if any.
    /// One line for the log, so a misbehaving turn can be read back. Typed text is
    /// never included (it may be private), only its length.
    pub fn summary(&self) -> String {
        let detail = match self.action {
            ActionKind::Type => format!(
                "{} chars",
                self.text.as_deref().unwrap_or("").chars().count()
            ),
            ActionKind::Key => self.text.clone().unwrap_or_default(),
            ActionKind::Tool => self.name.clone().unwrap_or_default(),
            ActionKind::Annotate => format!("{} shapes", self.shapes.as_ref().map_or(0, Vec::len)),
            ActionKind::Look => match self.view() {
                Some(n) => format!("monitor {n}"),
                None => "all monitors".into(),
            },
            _ => self
                .point()
                .map(|p| format!("({:.3}, {:.3})", p.x, p.y))
                .unwrap_or_default(),
        };
        format!(
            "{:?} {detail} {:?}",
            self.action,
            self.message.as_deref().unwrap_or("")
        )
    }

    pub fn point(&self) -> Option<Point> {
        Some(Point {
            x: self.x?,
            y: self.y?,
        })
    }

    /// The rectangle of a `highlight`, or a small box around a `point`.
    pub fn rect(&self) -> Option<Rect> {
        let p = self.point()?;
        Some(match (self.width, self.height) {
            (Some(width), Some(height)) => Rect {
                x: p.x,
                y: p.y,
                width,
                height,
            },
            _ => Rect {
                x: (p.x - 0.01).max(0.0),
                y: (p.y - 0.01).max(0.0),
                width: 0.02,
                height: 0.02,
            },
        })
    }

    /// The monitor a `look` asks for; `None` is all of them.
    pub fn view(&self) -> Option<usize> {
        self.monitor.as_ref().and_then(|m| m.index().ok().flatten())
    }

    /// Short label for confirmation prompts and logs.
    pub fn label(&self) -> String {
        let pct = |v: Option<f64>| (v.unwrap_or(0.0) * 100.0).round();
        match self.action {
            ActionKind::Click => {
                let kind = if self.double == Some(true) {
                    "Double-click"
                } else {
                    "Click"
                };
                format!("{kind} at {}%, {}%", pct(self.x), pct(self.y))
            }
            ActionKind::Scroll => format!("Scroll {} px", self.pixels.unwrap_or(0)),
            ActionKind::Type => format!("Type “{}”", self.text.as_deref().unwrap_or("")),
            ActionKind::Key => format!("Press {}", self.text.as_deref().unwrap_or("")),
            ActionKind::Tool => format!("Use tool {}", self.name.as_deref().unwrap_or("?")),
            _ => self.message.clone().unwrap_or_else(|| "Here".into()),
        }
    }

    /// Check the action is well formed. Returns it unchanged on success, but
    /// for `say` and shape text, which are cut to length after any secret value
    /// in them is replaced by its description (so a cut never leaves part of a
    /// card number to be spoken).
    pub fn validated(mut self) -> Result<Self> {
        self.say = self
            .say
            .take()
            .map(|t| {
                crate::memory::guard::redact(t.trim())
                    .chars()
                    .take(MAX_SAY_CHARS)
                    .collect::<String>()
            })
            .filter(|t| !t.is_empty());
        let bad = |why: &str| Err(CoreError::InvalidAction(why.to_string()));
        if self
            .message
            .as_ref()
            .is_some_and(|m| m.chars().count() > MAX_MESSAGE_CHARS)
        {
            return bad("message too long");
        }
        let in_unit = |v: Option<f64>| v.is_some_and(|v| (0.0..=1.0).contains(&v));
        match self.action {
            ActionKind::Point | ActionKind::Highlight | ActionKind::Click | ActionKind::Scroll => {
                if !in_unit(self.x) || !in_unit(self.y) {
                    return bad("x and y must be fractions between 0 and 1");
                }
                if self.action == ActionKind::Highlight {
                    let (x, y) = (self.x.unwrap_or(0.0), self.y.unwrap_or(0.0));
                    match (self.width, self.height) {
                        (Some(w), Some(h))
                            if w > 0.0 && h > 0.0 && x + w <= 1.0001 && y + h <= 1.0001 => {}
                        _ => return bad("highlight needs width and height inside the screen"),
                    }
                }
                if self.action == ActionKind::Scroll {
                    match self.pixels {
                        Some(p) if p != 0 && p.abs() <= MAX_SCROLL => {}
                        _ => return bad("scroll pixels must be non-zero and at most 1200"),
                    }
                }
            }
            ActionKind::Type => match self.text.as_deref() {
                Some(t)
                    if !t.is_empty()
                        && t.chars().count() <= MAX_TYPE_CHARS
                        && !t
                            .chars()
                            .any(|c| c.is_control() && !matches!(c, '\n' | '\t')) => {}
                _ => return bad("type text must be 1-4000 characters (newlines and tabs allowed)"),
            },
            ActionKind::Key => {
                let Some(chord) = self.text.as_deref() else {
                    return bad("key needs text");
                };
                crate::action::keys::parse_chord(chord).map_err(CoreError::InvalidAction)?;
            }
            ActionKind::Tool => {
                if self.name.as_deref().is_none_or(str::is_empty) {
                    return bad("tool needs a name");
                }
            }
            ActionKind::Annotate => {
                let shapes = self.shapes.take().unwrap_or_default();
                self.shapes = Some(shape::validated(shapes).map_err(CoreError::InvalidAction)?);
            }
            ActionKind::Look => {
                if let Some(m) = &self.monitor {
                    m.index().map_err(CoreError::InvalidAction)?;
                }
            }
            ActionKind::Done => {}
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(json: &str) -> Result<Action> {
        serde_json::from_str::<Action>(json).unwrap().validated()
    }

    #[test]
    fn say_is_kept_trimmed_and_capped() {
        let a = act(
            r#"{"action":"tool","name":"web_search","args":{},"say":"  Checking the weather. "}"#,
        )
        .unwrap();
        assert_eq!(a.say.as_deref(), Some("Checking the weather."));
        let long = "word ".repeat(100);
        let a = act(&format!(
            r#"{{"action":"done","message":"","say":"{long}"}}"#
        ))
        .unwrap();
        assert_eq!(a.say.unwrap().chars().count(), MAX_SAY_CHARS);
        assert!(
            act(r#"{"action":"done","say":"   "}"#)
                .unwrap()
                .say
                .is_none()
        );
        // Not serialized when absent, so old transcripts and the protocol stay tidy.
        let json = serde_json::to_string(&Action::done("hi")).unwrap();
        assert!(!json.contains("say"), "{json}");
    }

    #[test]
    fn valid_actions() {
        assert!(act(r#"{"action":"click","x":0.5,"y":0.5}"#).is_ok());
        assert!(act(r#"{"action":"highlight","x":0.1,"y":0.2,"width":0.2,"height":0.05}"#).is_ok());
        assert!(act(r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":-300}"#).is_ok());
        assert!(act(r#"{"action":"type","text":"hello"}"#).is_ok());
        assert!(act(r#"{"action":"key","text":"ctrl+l"}"#).is_ok());
        assert!(act(r#"{"action":"tool","name":"chart","args":{}}"#).is_ok());
        assert!(act(r#"{"action":"done","message":"ok"}"#).is_ok());
        let a = act(
            r#"{"action":"annotate","shapes":[{"type":"label","x":0.5,"y":0.5,"text":"Here"}]}"#,
        )
        .unwrap();
        assert_eq!(a.summary(), "Annotate 1 shapes \"\"");
        assert_eq!(
            act(r#"{"action":"look","monitor":2}"#).unwrap().view(),
            Some(2)
        );
        assert_eq!(
            act(r#"{"action":"look","monitor":"all"}"#).unwrap().view(),
            None
        );
        assert_eq!(act(r#"{"action":"look"}"#).unwrap().view(), None);
    }

    #[test]
    fn type_takes_long_and_multi_line_text() {
        let lines = act(r#"{"action":"type","text":"Dear Sam,\n\n\tThanks!"}"#).unwrap();
        assert_eq!(lines.text.as_deref(), Some("Dear Sam,\n\n\tThanks!"));
        let most = "x".repeat(MAX_TYPE_CHARS);
        let ok = format!(r#"{{"action":"type","text":"{most}"}}"#);
        assert!(act(&ok).is_ok());
        let over = format!(r#"{{"action":"type","text":"{most}y"}}"#);
        assert!(act(&over).is_err());
    }

    #[test]
    fn invalid_actions() {
        assert!(act(r#"{"action":"click","x":0.5}"#).is_err());
        assert!(
            act(r#"{"action":"highlight","x":0.9,"y":0.2,"width":0.2,"height":0.05}"#).is_err()
        );
        assert!(act(r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":0}"#).is_err());
        assert!(act(r#"{"action":"type","text":"a\u0007b"}"#).is_err());
        assert!(act(r#"{"action":"type","text":""}"#).is_err());
        assert!(act(r#"{"action":"key","text":"ctrl+nope"}"#).is_err());
        assert!(act(r#"{"action":"tool"}"#).is_err());
        assert!(act(r#"{"action":"annotate"}"#).is_err());
        assert!(act(r#"{"action":"annotate","shapes":[{"type":"point","x":2,"y":0}]}"#).is_err());
        assert!(act(r#"{"action":"look","monitor":0}"#).is_err());
    }

    #[test]
    fn needs_input_and_terminal() {
        assert!(ActionKind::Click.needs_input());
        assert!(!ActionKind::Point.needs_input());
        assert!(ActionKind::Highlight.is_terminal());
        assert!(!ActionKind::Tool.is_terminal());
        assert!(ActionKind::Annotate.is_terminal() && !ActionKind::Annotate.needs_input());
        assert!(!ActionKind::Look.is_terminal() && !ActionKind::Look.needs_input());
    }

    #[test]
    fn summary_hides_typed_text() {
        let typed =
            act(r#"{"action":"type","text":"my secret note","message":"Type note"}"#).unwrap();
        let line = typed.summary();
        assert!(
            line.contains("14 chars") && line.contains("Type note"),
            "{line}"
        );
        assert!(!line.contains("secret"));
        let tool = act(r#"{"action":"tool","name":"open_app","args":{"name":"x"}}"#).unwrap();
        assert!(tool.summary().contains("open_app"));
    }

    #[test]
    fn labels() {
        let a = act(r#"{"action":"click","x":0.25,"y":0.5,"double":true}"#).unwrap();
        assert_eq!(a.label(), "Double-click at 25%, 50%");
    }
}
