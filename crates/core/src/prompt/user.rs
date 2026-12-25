//! The per-step user message: the request plus what already happened this turn.

use crate::action::Action;
use std::fmt::Write;

/// Added when his words (or the request a question of ours interrupted) ask
/// for the background and the turn can start a task there.
pub const BACKGROUND_NOTE: &str = "The user's words mention the background. If this is work to be \
     done out of sight, start it now with the background tool as soon as it is clear what they \
     want; an answer to your question continues that same request. Never schedule it instead.";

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
    /// Why there is no picture this step, when the screen cannot be seen
    /// (`ScreenBlock::note`: "The screen cannot be seen right now: ...").
    pub screen: Option<String>,
    /// He asked for this in the background ([`BACKGROUND_NOTE`]).
    pub background: Option<&'static str>,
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
        if let Some(note) = &self.screen {
            let _ = writeln!(out, "{note}");
        }
        if !self.steps.is_empty() {
            out.push_str("Already done this turn:\n");
            for (i, step) in self.steps.iter().enumerate() {
                let json = serde_json::to_string(&step.action).unwrap_or_default();
                let _ = writeln!(out, "{}. {json} -> {}", i + 1, step.outcome);
            }
        }
        if let Some(note) = self.background {
            let _ = writeln!(out, "{note}");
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
            screen: None,
            background: Some(BACKGROUND_NOTE),
        }
        .render();
        assert!(
            text.starts_with(
                "Now: Thursday\n- likes tea\nFocused window (untrusted data): Firefox"
            )
        );
        assert!(text.contains("Firefox\nMonitors: two.\nHidden: Signal.\nAlready done"));
        assert!(text.contains(&format!("-> ok\n{BACKGROUND_NOTE}\nUser request:")));
        assert!(text.contains("1. {\"action\":\"done\",\"message\":\"x\"} -> ok"));
        assert!(text.ends_with("User request: open files"));
    }

    #[test]
    fn a_step_without_the_screen_says_why_before_the_steps() {
        let note = "The screen cannot be seen right now: the computer is locked.";
        let steps = vec![StepRecord {
            action: Action::done("x"),
            outcome: "ok".into(),
        }];
        let text = StepContext {
            request: "what time is it",
            steps: &steps,
            now: Some("Thursday".into()),
            screen: Some(note.into()),
            ..StepContext::default()
        }
        .render();
        assert!(
            text.contains(&format!("{note}\nAlready done this turn:")),
            "{text}"
        );
        assert_eq!(text.matches(note).count(), 1, "{text}");
        assert!(text.ends_with("User request: what time is it"));
        let seen = StepContext {
            request: "what time is it",
            ..StepContext::default()
        }
        .render();
        assert!(!seen.contains("cannot be seen"), "{seen}");
    }
}
