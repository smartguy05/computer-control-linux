//! The kinds of action a model may emit.

use serde::{Deserialize, Serialize};

/// One step the model asks for. Mirrors airglide's schema plus `tool`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionKind {
    /// Show a point on screen (guidance only).
    Point,
    /// Show a rectangle on screen (guidance only).
    Highlight,
    /// Draw several marks (arrows, labels, boxes, points) on screen (guidance only).
    Annotate,
    /// Choose which monitor the next screenshots show.
    Look,
    /// Click at (x, y).
    Click,
    /// Scroll at (x, y) by `pixels` (positive = up).
    Scroll,
    /// Type a single line of text into the focused control.
    Type,
    /// Press a key or chord, e.g. `return`, `ctrl+l`.
    Key,
    /// Call a named tool with JSON `args` (chart, diagram, open_app, …).
    Tool,
    /// Finish the turn with `message` as the answer.
    #[default]
    Done,
}

impl ActionKind {
    /// True for kinds that send input to the desktop and therefore need permission.
    pub fn needs_input(self) -> bool {
        matches!(self, Self::Click | Self::Scroll | Self::Type | Self::Key)
    }

    /// True for kinds that end the turn.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Done | Self::Point | Self::Highlight | Self::Annotate
        )
    }
}
