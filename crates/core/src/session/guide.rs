//! Steps that show rather than do: `point`, `highlight`, `annotate`, and `look`
//! (which monitor the next screenshots show).

use super::turn::{Agent, Turn};
use crate::action::{Action, ActionKind, Point, Rect};
use crate::event::AgentEvent;
use crate::traits::MonitorInfo;

/// The monitors as a line for the model, or `None` when there is no choice.
pub(super) fn monitors_line(monitors: &[MonitorInfo], view: Option<usize>) -> Option<String> {
    if monitors.len() < 2 {
        return None;
    }
    let list: Vec<String> = monitors.iter().map(MonitorInfo::describe).collect();
    let showing = match view {
        Some(n) => format!("only monitor {n}"),
        None => "all of them".into(),
    };
    Some(format!(
        "Monitors: {}. The screenshot shows {showing}.",
        list.join("; ")
    ))
}

impl Agent {
    /// The part of the desktop the model's fractions refer to.
    pub(super) async fn shown(&self) -> Rect {
        match &self.desktop {
            Some(d) if self.uses_screen() => d.shown().await,
            _ => Rect::FULL,
        }
    }

    /// Where a positional action lands on the whole desktop.
    pub(super) async fn desktop_point(&self, action: &Action) -> Option<Point> {
        let p = action.point()?;
        Some(self.shown().await.point(p))
    }

    /// `point`, `highlight` and `annotate`: draw, then end the turn with the message.
    pub(super) async fn guide(&self, turn: &Turn<'_>, action: Action) -> String {
        let worker = turn.worker;
        let message = action.message.clone().unwrap_or_default();
        let shown = self.shown().await;
        if action.action == ActionKind::Annotate {
            let shapes = action
                .shapes
                .clone()
                .unwrap_or_default()
                .into_iter()
                .map(|s| s.placed(shown))
                .collect();
            turn.emit(AgentEvent::Annotate {
                worker,
                shapes,
                message: message.clone(),
            });
            return message;
        }
        if let Some(rect) = action.rect() {
            turn.emit(AgentEvent::Highlight {
                worker,
                rect: shown.rect(rect),
                message: message.clone(),
            });
        }
        // Moving the real pointer is visible feedback that works even without an overlay.
        if let (Some(desktop), Some(p), true) =
            (&self.desktop, action.point(), self.settings.allow_actions)
            && let Err(e) = desktop.move_pointer(p).await
        {
            tracing::debug!("could not move pointer for guidance: {e}");
        }
        message
    }

    /// `look`: choose the monitor for the rest of the turn.
    pub(super) async fn look(&self, turn: &mut Turn<'_>, action: Action) {
        let Some(desktop) = self.desktop.as_ref().filter(|_| self.uses_screen()) else {
            turn.record(action, "not available: you are not given screenshots");
            return;
        };
        let monitors = desktop.monitors().await;
        let outcome = match action.view() {
            None => {
                turn.view = None;
                "now showing all monitors".to_string()
            }
            Some(n) => match monitors.iter().find(|m| m.index == n) {
                Some(m) => {
                    turn.view = Some(n);
                    format!(
                        "now showing {}; coordinates are fractions of it",
                        m.describe()
                    )
                }
                None if monitors.len() < 2 => "there is only one monitor".to_string(),
                None => format!("no monitor {n}; there are {}", monitors.len()),
            },
        };
        turn.record(action, outcome);
    }
}
