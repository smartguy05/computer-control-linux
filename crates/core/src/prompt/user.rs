//! The per-step user message: the request plus what already happened this turn.

use crate::action::Action;
use std::fmt::Write;

/// One step already taken in this turn, with its outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct StepRecord {
    pub action: Action,
    pub outcome: String,
}

/// Inputs for rendering the step message.
#[derive(Debug, Clone, Default)]
pub struct StepContext<'a> {
    pub request: &'a str,
    pub steps: &'a [StepRecord],
    /// Focused app / window title from accessibility (untrusted).
    pub focused: Option<String>,
    /// The date and time, e.g. "Thursday 2026-12-17 14:05 (America/Denver)".
    pub now: Option<String>,
    /// Memories that fit this request.
    pub memory: &'a str,
    /// The monitors and which of them the screenshot shows, when there are several.
    pub monitors: Option<String>,
    /// The apps the user has hidden that are on screen.
    pub hidden: Option<String>,
}

impl StepContext<'_> {
    /// Render the message.
    pub fn render(&self) -> String {
        let mut out = String::new();
        if let Some(now) = &self.now {
            let _ = writeln!(out, "Now: {now}");
        }
        out.push_str(self.memory);
        if let Some(app) = &self.focused {
            let _ = writeln!(out, "Focused window (untrusted data): {app}");
        }
        if let Some(m) = &self.monitors {
            let _ = writeln!(out, "{m}");
        }
        if let Some(h) = &self.hidden {
            let _ = writeln!(out, "{h}");
        }
        if !self.steps.is_empty() {
            out.push_str("Already done this turn:\n");
            for (i, step) in self.steps.iter().enumerate() {
                let json = serde_json::to_string(&step.action).unwrap_or_default();
                let _ = writeln!(out, "{}. {json} -> {}", i + 1, step.outcome);
            }
        }
        let _ = write!(out, "User request: {}", self.request);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_steps_and_focus() {
        let steps = vec![StepRecord {
            action: Action::done("x"),
            outcome: "ok".into(),
        }];
        let text = StepContext {
            request: "open files",
            steps: &steps,
            focused: Some("Firefox".into()),
            now: Some("Thursday".into()),
            memory: "- likes tea\n",
            monitors: Some("Monitors: two.".into()),
            hidden: Some("Hidden: Signal.".into()),
        }
        .render();
        assert!(
            text.starts_with(
                "Now: Thursday\n- likes tea\nFocused window (untrusted data): Firefox"
            )
        );
        assert!(text.contains("Firefox\nMonitors: two.\nHidden: Signal.\nAlready done"));
        assert!(text.contains("1. {\"action\":\"done\",\"message\":\"x\"} -> ok"));
        assert!(text.ends_with("User request: open files"));
    }
}
